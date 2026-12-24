//! What a release calls the things another release has too.

use ifc_schema::SchemaVersion;

/// Types of `from` that `into` has under another name, where the nearest
/// supertype would say less.
pub(super) fn type_name(name: &str, into: SchemaVersion) -> Option<&'static str> {
    let renamed = match into {
        SchemaVersion::Ifc2x3 => match name {
            "IFCDOORTYPE" => "IfcDoorStyle",
            "IFCWINDOWTYPE" => "IfcWindowStyle",
            "IFCBURNERTYPE" => "IfcGasTerminalType",
            "IFCEVENT" => "IfcProcedure",
            "IFCSTRUCTURALCURVEACTION" => "IfcStructuralLinearAction",
            "IFCSTRUCTURALSURFACEACTION" => "IfcStructuralPlanarAction",
            "IFCDISTRIBUTIONSYSTEM" | "IFCDISTRIBUTIONCIRCUIT" | "IFCBUILDINGSYSTEM" => "IfcSystem",
            _ => return facility(name),
        },
        SchemaVersion::Ifc4 => match name {
            "IFCELECTRICHEATERTYPE" => "IfcSpaceHeaterType",
            "IFCGASTERMINALTYPE" => "IfcBurnerType",
            "IFCELECTRICALELEMENT" => "IfcDistributionElement",
            "IFCELECTRICALCIRCUIT" => "IfcDistributionCircuit",
            "IFCEXTENDEDMATERIALPROPERTIES" => "IfcMaterialProperties",
            "IFCMAPCONVERSIONSCALED" => "IfcMapConversion",
            "IFCBUILTSYSTEM" => "IfcBuildingSystem",
            "IFCDISTRIBUTIONBOARD" => "IfcElectricDistributionBoard",
            "IFCDISTRIBUTIONBOARDTYPE" => "IfcElectricDistributionBoardType",
            "IFCQUANTITYNUMBER" => "IfcQuantityCount",
            _ => return facility(name),
        },
        SchemaVersion::Ifc4x3 => match name {
            "IFCDOORSTYLE" => "IfcDoorType",
            "IFCWINDOWSTYLE" => "IfcWindowType",
            "IFCPROXY" => "IfcBuildingElementProxy",
            "IFCELECTRICHEATERTYPE" => "IfcSpaceHeaterType",
            "IFCGASTERMINALTYPE" => "IfcBurnerType",
            "IFCELECTRICALELEMENT" => "IfcDistributionElement",
            "IFCELECTRICALCIRCUIT" => "IfcDistributionCircuit",
            "IFCEXTENDEDMATERIALPROPERTIES" => "IfcMaterialProperties",
            _ => return None,
        },
        _ => return None,
    };
    Some(renamed)
}

/// Infrastructure in a release that knows buildings only.
fn facility(name: &str) -> Option<&'static str> {
    Some(match name {
        "IFCFACILITY" | "IFCBRIDGE" | "IFCROAD" | "IFCRAILWAY" | "IFCMARINEFACILITY" => {
            "IfcBuilding"
        }
        "IFCFACILITYPARTCOMMON"
        | "IFCBRIDGEPART"
        | "IFCROADPART"
        | "IFCRAILWAYPART"
        | "IFCMARINEPART" => "IfcBuildingStorey",
        _ => return None,
    })
}

/// Names one attribute has had, IFC2X3 first.
const ATTRIBUTES: &[&[&str]] = &[
    &[
        "RequestID",
        "AssetID",
        "PermitID",
        "ProcedureID",
        "TaskId",
        "Identifier",
        "ResourceIdentifier",
        "ControlElementId",
        "DocumentId",
        "ItemReference",
        "ID",
        "Id",
        "Identification",
    ],
    &["ResourceGroup", "LongDescription"],
    &["ApprovalDateTime", "TimeOfApproval"],
    &["ApprovalStatus", "Status"],
    &["ApprovalLevel", "Level"],
    &["ApprovalQualifier", "Qualifier"],
    &["RelatedApproval", "RelatedApprovals"],
    &["CostType", "Category"],
    &["OverallWidth", "BottomFlangeWidth"],
    &["FlangeThickness", "BottomFlangeThickness"],
    &["FilletRadius", "BottomFlangeFilletRadius"],
    &["RelatedSpace", "RelatingSpace"],
    &["ExtendedProperties", "Properties"],
    &["TextureMaps", "Maps"],
    &["LinearStiffnessX", "TranslationalStiffnessX"],
    &["LinearStiffnessY", "TranslationalStiffnessY"],
    &["LinearStiffnessZ", "TranslationalStiffnessZ"],
    &[
        "LinearStiffnessByLengthX",
        "TranslationalStiffnessByLengthX",
    ],
    &[
        "LinearStiffnessByLengthY",
        "TranslationalStiffnessByLengthY",
    ],
    &[
        "LinearStiffnessByLengthZ",
        "TranslationalStiffnessByLengthZ",
    ],
    &["LinearStiffnessByAreaX", "TranslationalStiffnessByAreaX"],
    &["LinearStiffnessByAreaY", "TranslationalStiffnessByAreaY"],
    &["LinearStiffnessByAreaZ", "TranslationalStiffnessByAreaZ"],
    &["Expression", "MaterialExpression"],
    &["CurveFont", "CurveStyleFont"],
    &["Axis", "AxisDirection"],
    &["Start", "StartDate"],
    &["Finish", "FinishDate"],
    &["CountValue", "NumberValue"],
];

/// Names that hold on some types only: elsewhere they are two attributes.
const ON_TYPE: &[(&str, &[&str])] = &[
    ("IfcSpace", &["InteriorOrExteriorSpace", "PredefinedType"]),
    (
        "IfcBuildingElementProxy",
        &["CompositionType", "PredefinedType"],
    ),
    ("IfcProxy", &["ProxyType", "PredefinedType"]),
    ("IfcInventory", &["InventoryType", "PredefinedType"]),
    ("IfcProcedure", &["ProcedureType", "PredefinedType"]),
    ("IfcRamp", &["ShapeType", "PredefinedType"]),
    ("IfcRoof", &["ShapeType", "PredefinedType"]),
    ("IfcStair", &["ShapeType", "PredefinedType"]),
    ("IfcReinforcingBar", &["BarRole", "PredefinedType"]),
    ("IfcWindowStyle", &["OperationType", "PartitioningType"]),
    ("IfcWindowType", &["OperationType", "PartitioningType"]),
    ("IfcClassification", &["Location", "Specification"]),
    ("IfcProperty", &["Description", "Specification"]),
];

/// The other names `attribute` of a type may have; `is` tells whether the type
/// is one of a class.
pub(super) fn attribute_names(
    attribute: &str,
    is: impl Fn(&str) -> bool,
) -> impl Iterator<Item = &'static str> {
    let on_type = ON_TYPE
        .iter()
        .filter(|(class, _)| is(class))
        .map(|(_, names)| *names);
    let names: Vec<&'static str> = on_type
        .chain(ATTRIBUTES.iter().copied())
        .filter(|names| {
            names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(attribute))
        })
        .flatten()
        .copied()
        .collect();
    names.into_iter()
}

/// The property set the buildingSMART templates have for a typed set of
/// IFC2X3; `None` for one without.
pub(super) fn property_set(name: &str) -> Option<&'static str> {
    Some(match name {
        "IFCGENERALMATERIALPROPERTIES" => "Pset_MaterialCommon",
        "IFCMECHANICALMATERIALPROPERTIES" => "Pset_MaterialMechanical",
        "IFCMECHANICALCONCRETEMATERIALPROPERTIES" => "Pset_MaterialConcrete",
        "IFCMECHANICALSTEELMATERIALPROPERTIES" => "Pset_MaterialSteel",
        "IFCTHERMALMATERIALPROPERTIES" => "Pset_MaterialThermal",
        "IFCHYGROSCOPICMATERIALPROPERTIES" => "Pset_MaterialHygroscopic",
        "IFCOPTICALMATERIALPROPERTIES" => "Pset_MaterialOptical",
        "IFCFUELPROPERTIES" => "Pset_MaterialFuel",
        "IFCENERGYPROPERTIES" => "Pset_MaterialEnergy",
        "IFCWATERPROPERTIES" => "Pset_MaterialWater",
        "IFCPRODUCTSOFCOMBUSTIONPROPERTIES" => "Pset_MaterialCombustion",
        _ => return None,
    })
}
