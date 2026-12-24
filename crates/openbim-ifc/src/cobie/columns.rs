//! The sheets of COBie 2.4: their columns in order, and the rule for each
//! column in a design and in a construction handover, from `COBieRules.sch`.

/// What a cell has to hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rule {
    /// Something other than `n/a`.
    Text,
    /// Anything, `n/a` too.
    Free,
    /// A number or `n/a`.
    Number,
    /// A number that is not negative, or `n/a`.
    Size,
    /// `YYYY-MM-DDThh:mm:ss`.
    DateTime,
    /// An address.
    Email,
    /// The name of a row of this sheet.
    In(&'static str),
    /// The same or `n/a`.
    InOrNone(&'static str),
    /// Names of rows of this sheet with commas between them.
    ListIn(&'static str),
    /// The same or `n/a`.
    ListInOrNone(&'static str),
    /// The name of a row of the sheet `SheetName` states.
    Row,
    /// The same or `n/a`.
    RowOrNone,
    /// Names of rows of that sheet with commas between them.
    Rows,
    /// `Type` or `Component`.
    TypeOrComponent,
}

pub(super) struct Column {
    pub(super) name: &'static str,
    pub(super) design: Rule,
    pub(super) construction: Rule,
}

pub(super) struct Layout {
    pub(super) name: &'static str,
    /// Whether the checker wants a row at least.
    pub(super) needed: bool,
    /// The columns no two rows may agree in.
    pub(super) key: &'static [&'static str],
    pub(super) columns: &'static [Column],
}

const fn both(name: &'static str, rule: Rule) -> Column {
    later(name, rule, rule)
}

/// A column a construction handover wants more of.
const fn later(name: &'static str, design: Rule, construction: Rule) -> Column {
    Column {
        name,
        design,
        construction,
    }
}

const NAME: Column = both("Name", Text);
const CREATED_BY: Column = both("CreatedBy", In("Contact"));
const CREATED_ON: Column = both("CreatedOn", DateTime);
const CATEGORY: Column = both("Category", Text);
const DESCRIPTION: Column = both("Description", Free);
const SYSTEM: Column = both("ExternalSystem", Free);
const OBJECT: Column = both("ExternalObject", Free);
const IDENTIFIER: Column = both("ExternalIdentifier", Free);

use Rule::{
    DateTime, Email, Free, In, InOrNone, ListIn, ListInOrNone, Number, Row, RowOrNone, Rows, Size,
    Text, TypeOrComponent,
};

pub(super) const LAYOUTS: [Layout; 15] = [
    Layout {
        name: "Contact",
        needed: true,
        key: &["Email"],
        columns: &[
            both("Email", Email),
            CREATED_BY,
            CREATED_ON,
            CATEGORY,
            both("Company", Text),
            both("Phone", Text),
            SYSTEM,
            OBJECT,
            IDENTIFIER,
            both("Department", Free),
            both("OrganizationCode", Free),
            both("GivenName", Free),
            both("FamilyName", Free),
            both("Street", Free),
            both("PostalBox", Free),
            both("Town", Free),
            both("StateRegion", Free),
            both("PostalCode", Free),
            both("Country", Free),
        ],
    },
    Layout {
        name: "Facility",
        needed: true,
        key: &["Name"],
        columns: &[
            NAME,
            CREATED_BY,
            CREATED_ON,
            CATEGORY,
            both("ProjectName", Text),
            both("SiteName", Text),
            both("LinearUnits", Text),
            both("AreaUnits", Text),
            both("VolumeUnits", Text),
            both("CurrencyUnit", Text),
            both("AreaMeasurement", Text),
            SYSTEM,
            both("ExternalProjectObject", Free),
            both("ExternalProjectIdentifier", Free),
            both("ExternalSiteObject", Free),
            both("ExternalSiteIdentifier", Free),
            both("ExternalFacilityObject", Free),
            both("ExternalFacilityIdentifier", Free),
            DESCRIPTION,
            both("ProjectDescription", Free),
            both("SiteDescription", Free),
            both("Phase", Free),
        ],
    },
    Layout {
        name: "Floor",
        needed: true,
        key: &["Name"],
        columns: &[
            NAME,
            CREATED_BY,
            CREATED_ON,
            CATEGORY,
            SYSTEM,
            OBJECT,
            IDENTIFIER,
            DESCRIPTION,
            both("Elevation", Number),
            both("Height", Size),
        ],
    },
    Layout {
        name: "Space",
        needed: true,
        key: &["Name"],
        columns: &[
            NAME,
            CREATED_BY,
            CREATED_ON,
            CATEGORY,
            both("FloorName", In("Floor")),
            both("Description", Text),
            SYSTEM,
            OBJECT,
            IDENTIFIER,
            both("RoomTag", Free),
            both("UsableHeight", Size),
            both("GrossArea", Size),
            both("NetArea", Size),
        ],
    },
    Layout {
        name: "Zone",
        needed: false,
        key: &["Name", "Category", "SpaceNames"],
        columns: &[
            NAME,
            CREATED_BY,
            CREATED_ON,
            CATEGORY,
            both("SpaceNames", ListIn("Space")),
            SYSTEM,
            OBJECT,
            IDENTIFIER,
            DESCRIPTION,
        ],
    },
    Layout {
        name: "Type",
        needed: true,
        key: &["Name"],
        columns: &[
            NAME,
            CREATED_BY,
            CREATED_ON,
            CATEGORY,
            DESCRIPTION,
            both("AssetType", Text),
            later("Manufacturer", InOrNone("Contact"), In("Contact")),
            later("ModelNumber", Free, Text),
            later("WarrantyGuarantorParts", InOrNone("Contact"), In("Contact")),
            both("WarrantyDurationParts", Size),
            later("WarrantyGuarantorLabor", InOrNone("Contact"), In("Contact")),
            both("WarrantyDurationLabor", Size),
            later("WarrantyDurationUnit", Free, Text),
            SYSTEM,
            OBJECT,
            IDENTIFIER,
            both("ReplacementCost", Size),
            both("ExpectedLife", Size),
            later("DurationUnit", Free, Text),
            both("WarrantyDescription", Free),
            both("NominalLength", Size),
            both("NominalWidth", Size),
            both("NominalHeight", Size),
            both("ModelReference", Free),
            both("Shape", Free),
            both("Size", Free),
            both("Color", Free),
            both("Finish", Free),
            both("Grade", Free),
            both("Material", Free),
            both("Constituents", Free),
            both("Features", Free),
            both("AccessibilityPerformance", Free),
            both("CodePerformance", Free),
            both("SustainabilityPerformance", Free),
        ],
    },
    Layout {
        name: "Component",
        needed: true,
        key: &["Name"],
        columns: &[
            NAME,
            CREATED_BY,
            CREATED_ON,
            both("TypeName", In("Type")),
            both("Space", In("Space")),
            both("Description", Text),
            SYSTEM,
            OBJECT,
            IDENTIFIER,
            both("SerialNumber", Free),
            later("InstallationDate", Free, Text),
            later("WarrantyStartDate", Free, Text),
            both("TagNumber", Free),
            both("BarCode", Free),
            both("AssetIdentifier", Free),
        ],
    },
    Layout {
        name: "System",
        needed: false,
        key: &["Name", "Category", "ComponentNames"],
        columns: &[
            NAME,
            CREATED_BY,
            CREATED_ON,
            CATEGORY,
            both("ComponentNames", ListIn("Component")),
            SYSTEM,
            OBJECT,
            IDENTIFIER,
            DESCRIPTION,
        ],
    },
    Layout {
        name: "Assembly",
        needed: false,
        key: &["Name"],
        columns: &[
            NAME,
            CREATED_BY,
            CREATED_ON,
            both("SheetName", TypeOrComponent),
            both("ParentName", Row),
            both("ChildNames", Rows),
            both("AssemblyType", Text),
            SYSTEM,
            OBJECT,
            IDENTIFIER,
            DESCRIPTION,
        ],
    },
    Layout {
        name: "Connection",
        needed: false,
        key: &["Name"],
        columns: &[
            NAME,
            CREATED_BY,
            CREATED_ON,
            both("ConnectionType", Text),
            both("SheetName", TypeOrComponent),
            both("RowName1", Row),
            both("RowName2", Row),
            both("RealizingElement", RowOrNone),
            both("PortName1", Text),
            both("PortName2", Text),
            SYSTEM,
            OBJECT,
            IDENTIFIER,
            DESCRIPTION,
        ],
    },
    Layout {
        name: "Spare",
        needed: false,
        key: &["Name", "TypeName"],
        columns: &[
            NAME,
            CREATED_BY,
            CREATED_ON,
            CATEGORY,
            both("TypeName", In("Type")),
            both("Suppliers", ListIn("Contact")),
            SYSTEM,
            OBJECT,
            IDENTIFIER,
            DESCRIPTION,
            both("SetNumber", Free),
            both("PartNumber", Free),
        ],
    },
    Layout {
        name: "Resource",
        needed: false,
        key: &["Name"],
        columns: &[
            NAME,
            CREATED_BY,
            CREATED_ON,
            CATEGORY,
            SYSTEM,
            OBJECT,
            IDENTIFIER,
            DESCRIPTION,
        ],
    },
    Layout {
        name: "Job",
        needed: false,
        key: &["Name", "TypeName", "TaskNumber"],
        columns: &[
            NAME,
            CREATED_BY,
            CREATED_ON,
            CATEGORY,
            both("Status", Text),
            both("TypeName", In("Type")),
            DESCRIPTION,
            both("Duration", Free),
            both("DurationUnit", Free),
            both("Start", Free),
            both("TaskStartUnit", Free),
            both("Frequency", Free),
            both("FrequencyUnit", Free),
            SYSTEM,
            OBJECT,
            IDENTIFIER,
            both("TaskNumber", Free),
            both("Priors", Free),
            both("ResourceNames", ListInOrNone("Resource")),
        ],
    },
    Layout {
        name: "Document",
        needed: false,
        key: &["Name", "Stage", "SheetName", "RowName"],
        columns: &[
            NAME,
            CREATED_BY,
            CREATED_ON,
            CATEGORY,
            both("ApprovalBy", Free),
            both("Stage", Text),
            both("SheetName", Text),
            both("RowName", Row),
            later("Directory", Free, Text),
            later("File", Free, Text),
            SYSTEM,
            OBJECT,
            IDENTIFIER,
            DESCRIPTION,
            both("Reference", Free),
        ],
    },
    Layout {
        name: "Attribute",
        needed: false,
        key: &["Name", "SheetName", "RowName", "Category"],
        columns: &[
            NAME,
            CREATED_BY,
            CREATED_ON,
            CATEGORY,
            both("SheetName", Text),
            both("RowName", Row),
            both("Value", Free),
            both("Unit", Free),
            SYSTEM,
            OBJECT,
            IDENTIFIER,
            DESCRIPTION,
            both("AllowedValues", Free),
        ],
    },
];

/// Elements nobody maintains one by one, as the format's own converter leaves
/// them out, and what IFC4X3 added of the same kind. The type of each is left
/// out with it.
pub(super) const EXCLUDED: [&str; 34] = [
    "IfcBeam",
    "IfcBuildingElementPart",
    "IfcColumn",
    "IfcCourse",
    "IfcCovering",
    "IfcCurtainWall",
    "IfcDeepFoundation",
    "IfcEarthworksCut",
    "IfcEarthworksElement",
    "IfcElementAssembly",
    "IfcFastener",
    "IfcFeatureElement",
    "IfcFlowFitting",
    "IfcFlowSegment",
    "IfcFooting",
    "IfcGeotechnicalElement",
    "IfcKerb",
    "IfcMechanicalFastener",
    "IfcMember",
    "IfcPavement",
    "IfcPile",
    "IfcPlate",
    "IfcRail",
    "IfcRailing",
    "IfcRamp",
    "IfcRampFlight",
    "IfcReinforcingElement",
    "IfcRoof",
    "IfcSlab",
    "IfcStair",
    "IfcStairFlight",
    "IfcTrackElement",
    "IfcVirtualElement",
    "IfcWall",
];
