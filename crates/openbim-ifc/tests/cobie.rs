//! COBie 2.4 tables (#477): a model that states everything passes the checker's
//! rules, and one that does not is told what it lacks.
#![cfg(all(feature = "cobie", feature = "schema", feature = "step"))]

use ifc::cobie::{export, Cobie, CobieError, CobieOptions, CobiePhase, CobieReason};
use ifc::{Codec, Model, StepCodec};

fn parse(release: &str, data: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\n\
FILE_SCHEMA(('{release}'));\nENDSEC;\nDATA;\n{data}\nENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

/// A house of two rooms with a pump and a tank, its owner's e-mail, a
/// maintenance task, a spare part and a manual.
const HOUSE: &str = "\
#1=IFCPERSON($,'Doe','Ada',$,$,$,(#2),(#3));
#2=IFCACTORROLE(.USERDEFINED.,'Facility manager',$);
#3=IFCTELECOMADDRESS($,$,$,('+49 1'),$,$,('ada@owner.example'),$,$);
#4=IFCORGANIZATION('OWN','Owner',$,$,(#5));
#5=IFCPOSTALADDRESS($,$,$,'Dept. 1',('Main St. 1'),$,'Weimar',$,'99423','DE');
#6=IFCPERSONANDORGANIZATION(#1,#4,$);
#7=IFCAPPLICATION(#4,'1','Modeller','M');
#8=IFCOWNERHISTORY(#6,#7,$,$,$,$,$,1735027200);
#10=IFCPROJECT('0Cobie0000000000000010',#8,'Project',$,$,$,'Handover',$,#11);
#11=IFCUNITASSIGNMENT((#12,#13,#14,#15));
#12=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#13=IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.);
#14=IFCSIUNIT(*,.VOLUMEUNIT.,$,.CUBIC_METRE.);
#15=IFCMONETARYUNIT('EUR');
#20=IFCSITE('0Cobie0000000000000020',#8,'Site',$,$,$,$,$,.ELEMENT.,$,$,$,$,$);
#21=IFCBUILDING('0Cobie0000000000000021',#8,'House',$,$,$,$,$,.ELEMENT.,$,$,$);
#22=IFCBUILDINGSTOREY('0Cobie0000000000000022',#8,'Ground',$,$,$,$,$,.ELEMENT.,-150.);
#23=IFCSPACE('0Cobie0000000000000023',#8,'001',$,$,$,$,'Plant room',.ELEMENT.,$,$);
#24=IFCSPACE('0Cobie0000000000000024',#8,'002','Store, small',$,$,$,$,.ELEMENT.,$,$);
#25=IFCRELAGGREGATES('0Cobie0000000000000025',#8,$,$,#10,(#20));
#26=IFCRELAGGREGATES('0Cobie0000000000000026',#8,$,$,#20,(#21));
#27=IFCRELAGGREGATES('0Cobie0000000000000027',#8,$,$,#21,(#22));
#28=IFCRELAGGREGATES('0Cobie0000000000000028',#8,$,$,#22,(#23,#24));
#30=IFCELEMENTQUANTITY('0Cobie0000000000000030',#8,'Qto_SpaceBaseQuantities',$,'NRM',(#31,#32,#33));
#31=IFCQUANTITYAREA('NetFloorArea',$,$,12.5,$);
#32=IFCQUANTITYLENGTH('FinishCeilingHeight',$,$,2600.,$);
#33=IFCQUANTITYVOLUME('NetVolume',$,$,32.5,$);
#34=IFCRELDEFINESBYPROPERTIES('0Cobie0000000000000034',#8,$,$,(#23),#30);
#40=IFCPUMPTYPE('0Cobie0000000000000040',#8,'Pump P1','Circulator',$,(#50,#53,#56),$,$,$,.CIRCULATOR.);
#41=IFCPUMP('0Cobie0000000000000041',#8,'Pump 1','In the corner',$,$,$,$,.CIRCULATOR.);
#42=IFCTANKTYPE('0Cobie0000000000000042',#8,'Tank T1',$,$,(#50,#53,#56),$,$,$,.VESSEL.);
#43=IFCTANK('0Cobie0000000000000043',#8,'Tank 1','Buffer',$,$,$,$,.VESSEL.);
#44=IFCRELDEFINESBYTYPE('0Cobie0000000000000044',#8,$,$,(#41),#40);
#45=IFCRELDEFINESBYTYPE('0Cobie0000000000000045',#8,$,$,(#43),#42);
#46=IFCRELCONTAINEDINSPATIALSTRUCTURE('0Cobie0000000000000046',#8,$,$,(#41,#43),#23);
#47=IFCPIPESEGMENT('0Cobie0000000000000047',#8,'Pipe',$,$,$,$,$,.RIGIDSEGMENT.);
#48=IFCRELCONTAINEDINSPATIALSTRUCTURE('0Cobie0000000000000048',#8,$,$,(#47),#22);
#50=IFCPROPERTYSET('0Cobie0000000000000050',#8,'Pset_ManufacturerTypeInformation',$,(#51,#52));
#51=IFCPROPERTYSINGLEVALUE('Manufacturer',$,IFCLABEL('Ada@Owner.example'),$);
#52=IFCPROPERTYSINGLEVALUE('ModelLabel',$,IFCLABEL('P1-X'),$);
#53=IFCPROPERTYSET('0Cobie0000000000000053',#8,'Pset_Warranty',$,(#54,#55));
#54=IFCPROPERTYSINGLEVALUE('WarrantyPeriod',$,IFCDURATION('P2Y'),$);
#55=IFCPROPERTYSINGLEVALUE('PointOfContact',$,IFCLABEL('ada@owner.example'),$);
#56=IFCPROPERTYSET('0Cobie0000000000000056',#8,'COBie_Asset',$,(#57,#58,#59));
#57=IFCPROPERTYSINGLEVALUE('AssetType',$,IFCLABEL('Fixed'),$);
#58=IFCPROPERTYSINGLEVALUE('NominalLength',$,IFCLENGTHMEASURE(0.4),#59000);
#59=IFCPROPERTYBOUNDEDVALUE('ServiceLifeDuration',$,$,$,$,IFCDURATION('P15Y'));
#59000=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#60=IFCPROPERTYSET('0Cobie0000000000000060',#8,'Pset_Installation',$,(#61,#62,#63,#64));
#61=IFCPROPERTYSINGLEVALUE('InstallationDate',$,IFCDATE('2026-01-02'),$);
#62=IFCPROPERTYSINGLEVALUE('WarrantyStartDate',$,IFCDATE('2026-02-03'),$);
#63=IFCPROPERTYENUMERATEDVALUE('Status',$,(IFCLABEL('NEW')),#65);
#64=IFCPROPERTYSINGLEVALUE('Insulated',$,IFCBOOLEAN(.T.),$);
#65=IFCPROPERTYENUMERATION('PEnum_Status',(IFCLABEL('NEW'),IFCLABEL('EXISTING')),$);
#66=IFCRELDEFINESBYPROPERTIES('0Cobie0000000000000066',#8,$,$,(#41,#43),#60);
#70=IFCCLASSIFICATIONREFERENCE($,'11','Dwelling',$,$,$);
#71=IFCRELASSOCIATESCLASSIFICATION('0Cobie0000000000000071',#8,$,$,(#21,#22,#23,#24,#40,#42),#70);
#72=IFCZONE('0Cobie0000000000000072',#8,'Zone A',$,'Fire',$);
#73=IFCRELASSIGNSTOGROUP('0Cobie0000000000000073',#8,$,$,(#23,#24),$,#72);
#74=IFCDISTRIBUTIONSYSTEM('0Cobie0000000000000074',#8,'Heating',$,$,$,.HEATING.);
#75=IFCRELASSIGNSTOGROUP('0Cobie0000000000000075',#8,$,$,(#41,#43,#47),$,#74);
#80=IFCDISTRIBUTIONPORT('0Cobie0000000000000080',#8,'Out',$,$,$,$,.SOURCE.,.PIPE.,.HEATING.);
#81=IFCDISTRIBUTIONPORT('0Cobie0000000000000081',#8,'In',$,$,$,$,.SINK.,.PIPE.,.HEATING.);
#82=IFCRELNESTS('0Cobie0000000000000082',#8,$,$,#41,(#80));
#83=IFCRELNESTS('0Cobie0000000000000083',#8,$,$,#43,(#81));
#84=IFCRELCONNECTSPORTS('0Cobie0000000000000084',#8,'Pump to tank',$,#80,#81,$);
#90=IFCTASK('0Cobie0000000000000090',#8,'Service',$,$,'M1',$,'Not started',$,.F.,$,#91,.MAINTENANCE.);
#91=IFCTASKTIME($,$,$,$,'PT2H',$,$,$,$,$,$,$,$,$,$,$,$,$,$,$);
#92=IFCTASK('0Cobie0000000000000092',#8,'Inspect',$,$,'M0',$,'Not started',$,.F.,$,$,.MAINTENANCE.);
#93=IFCRELSEQUENCE('0Cobie0000000000000093',#8,$,$,#92,#90,$,$,$);
#94=IFCRELASSIGNSTOPROCESS('0Cobie0000000000000094',#8,$,$,(#40,#95),$,#90,$);
#95=IFCCONSTRUCTIONEQUIPMENTRESOURCE('0Cobie0000000000000095',#8,'Wrench',$,'Tool',$,$,$,$,$,$);
#96=IFCCONSTRUCTIONPRODUCTRESOURCE('0Cobie0000000000000096',#8,'Seal',$,'Part',$,$,$,$,$,$);
#97=IFCRELASSIGNSTORESOURCE('0Cobie0000000000000097',#8,$,$,(#40),$,#96);
#98=IFCPROPERTYSET('0Cobie0000000000000098',#8,'COBie_Spare',$,(#99));
#99=IFCPROPERTYSINGLEVALUE('Suppliers',$,IFCLABEL('ada@owner.example'),$);
#100=IFCRELDEFINESBYPROPERTIES('0Cobie0000000000000100',#8,$,$,(#96),#98);
#101=IFCDOCUMENTINFORMATION('DOC-1','Pump manual',$,'https://docs.example/p1/manual.pdf','Manual',$,'As built',$,$,$,$,$,$,$,$,$,$);
#102=IFCRELASSOCIATESDOCUMENT('0Cobie0000000000000102',#8,$,$,(#40),#101);";

fn options() -> CobieOptions {
    let mut options = CobieOptions::default();
    options.attribute_category = Some("As Built".to_owned());
    options
}

fn made(model: &Model) -> Cobie {
    export(model, &options()).expect("exports")
}

/// The cells of `columns` in every row of `sheet`.
fn cells<'c>(cobie: &'c Cobie, sheet: &str, columns: &[&str]) -> Vec<Vec<&'c str>> {
    let table = cobie.sheet(sheet).expect("a sheet");
    let at = |name: &&str| {
        let found = table.header.iter().position(|own| own == name);
        found.unwrap_or_else(|| panic!("{sheet} has no column {name}"))
    };
    let at: Vec<usize> = columns.iter().map(at).collect();
    let row = |row: &'c Vec<String>| at.iter().map(|at| &*row[*at]).collect();
    table.rows.iter().map(row).collect()
}

#[test]
fn a_complete_model_passes_the_rules() {
    for release in ["IFC4", "IFC4X3_ADD2"] {
        let cobie = made(&parse(release, HOUSE));
        for phase in [CobiePhase::Design, CobiePhase::Construction] {
            let found = cobie.check(phase);
            assert!(found.is_empty(), "{release} {phase:?}: {found:#?}");
        }
        let full = cobie
            .sheets
            .iter()
            .filter(|sheet| !sheet.table.rows.is_empty());
        let names: Vec<&str> = full.map(|sheet| sheet.name).collect();
        // No component is part of another.
        assert_eq!(names.len(), 14, "{names:?}");
        let [note] = &cobie.notes[..] else {
            panic!("{:?}", cobie.notes);
        };
        assert_eq!(
            (note.entity.0, note.reason),
            (92, CobieReason::TaskWithoutType)
        );
    }
}

#[test]
fn the_sheets_have_what_the_model_states() {
    let cobie = made(&parse("IFC4", HOUSE));
    let get = |sheet, columns: &[&str]| cells(&cobie, sheet, columns);
    assert_eq!(
        get(
            "Contact",
            &[
                "Email",
                "CreatedBy",
                "CreatedOn",
                "Category",
                "Company",
                "Street"
            ]
        ),
        [[
            "ada@owner.example",
            "ada@owner.example",
            "2024-12-24T08:00:00",
            "Facility manager",
            "Owner",
            "Main St. 1"
        ]]
    );
    let facility = [
        "Category",
        "SiteName",
        "LinearUnits",
        "AreaUnits",
        "AreaMeasurement",
    ];
    assert_eq!(
        get("Facility", &facility),
        [[
            "11 : Dwelling",
            "Site",
            "millimeters",
            "square meters",
            "NRM"
        ]]
    );
    assert_eq!(
        get("Floor", &["Name", "Elevation", "Height"]),
        [["Ground", "-150", "n/a"]]
    );
    assert_eq!(
        get(
            "Space",
            &[
                "Name",
                "Description",
                "FloorName",
                "UsableHeight",
                "NetArea"
            ]
        ),
        [
            ["001", "Plant room", "Ground", "2600", "12.5"],
            ["002", "Store, small", "Ground", "n/a", "n/a"],
        ]
    );
    let of_type = [
        "Name",
        "ModelNumber",
        "WarrantyDurationParts",
        "WarrantyDurationUnit",
        "ExpectedLife",
        "DurationUnit",
        "NominalLength",
    ];
    assert_eq!(
        get("Type", &of_type)[0],
        ["Pump P1", "P1-X", "2", "year", "15", "year", "n/a"]
    );
    // The pipe is no component.
    assert_eq!(
        get(
            "Component",
            &["Name", "TypeName", "Space", "InstallationDate"]
        ),
        [
            ["Pump 1", "Pump P1", "001", "2026-01-02"],
            ["Tank 1", "Tank T1", "001", "2026-01-02"],
        ]
    );
    assert_eq!(
        get("Zone", &["Name", "SpaceNames"]),
        [["Zone A", "001"], ["Zone A", "002"]]
    );
    assert_eq!(
        get("System", &["Category", "ComponentNames"]),
        [["HEATING", "Pump 1"], ["HEATING", "Tank 1"]]
    );
    assert_eq!(
        get(
            "Connection",
            &["RowName1", "RowName2", "PortName1", "ConnectionType"]
        ),
        [["Pump 1", "Tank 1", "Out", "HEATING"]]
    );
    let job = [
        "TypeName",
        "Duration",
        "DurationUnit",
        "TaskNumber",
        "Priors",
        "ResourceNames",
    ];
    assert_eq!(
        get("Job", &job),
        [["Pump P1", "2", "hour", "M1", "M0", "Wrench"]]
    );
    assert_eq!(get("Spare", &["Name", "TypeName"]), [["Seal", "Pump P1"]]);
    assert_eq!(
        get(
            "Document",
            &["SheetName", "RowName", "Directory", "File", "Reference"]
        ),
        [[
            "Type",
            "Pump P1",
            "https://docs.example/p1/",
            "manual.pdf",
            "DOC-1"
        ]]
    );
    let attributes = get(
        "Attribute",
        &["RowName", "Name", "Value", "Unit", "AllowedValues"],
    );
    for expected in [
        ["001", "NetVolume", "32.5", "cubic meters", "n/a"],
        // Another unit than the project's: not in the column, which has none.
        ["Pump P1", "NominalLength", "0.4", "meters", "n/a"],
        ["Pump 1", "Status", "NEW", "n/a", "NEW,EXISTING"],
        ["Tank 1", "Insulated", "Yes", "n/a", "n/a"],
    ] {
        assert!(
            attributes.contains(&expected.to_vec()),
            "{expected:?}: {attributes:?}"
        );
    }
}

/// What a check says, as `Sheet.Column code`.
fn said(cobie: &Cobie, phase: CobiePhase) -> Vec<String> {
    let line = |finding: ifc::cobie::CobieFinding| {
        let column = finding.column.unwrap_or("*");
        format!("{}.{column} {}", finding.sheet, finding.problem.code())
    };
    cobie.check(phase).into_iter().map(line).collect()
}

#[test]
fn what_is_missing_is_named_not_made_up() {
    // No history on the pump, no serial data on either, one name twice, a
    // maker who is no contact, a pump on the storey instead of in a room.
    let data = HOUSE
        .replace("'0Cobie0000000000000041',#8", "'0Cobie0000000000000041',$")
        .replace("'Tank 1'", "'PUMP  1'")
        .replace("IFCLABEL('Ada@Owner.example')", "IFCLABEL('Acme')")
        .replace("(#41,#43),#60", "(#43),#60")
        .replace("$,$,(#41,#43),#23", "$,$,(#41,#43),#22");
    let cobie = made(&parse("IFC4", &data));
    let construction = said(&cobie, CobiePhase::Construction);
    for expected in [
        "Component.CreatedBy missing",
        "Component.CreatedOn missing",
        "Component.Space missing",
        "Component.InstallationDate missing",
        "Component.Name duplicate",
        "Type.Manufacturer no-such-row",
    ] {
        assert!(
            construction.iter().any(|line| line == expected),
            "{expected}: {construction:?}"
        );
    }
    let design = said(&cobie, CobiePhase::Design);
    assert!(
        !design.contains(&"Component.InstallationDate missing".to_owned()),
        "{design:?}"
    );
    // A wrong contact is wrong at any time; only none at all may wait.
    assert!(design.contains(&"Type.Manufacturer no-such-row".to_owned()));
}

#[test]
fn an_empty_model_lacks_every_needed_sheet() {
    let cobie = made(&parse("IFC4", ""));
    let expected = ["Contact", "Facility", "Floor", "Space", "Type", "Component"];
    let expected = expected.map(|sheet| format!("{sheet}.* no-rows"));
    assert_eq!(said(&cobie, CobiePhase::Design), expected);
    assert_eq!(cobie.sheets.len(), 15);
}

#[test]
fn excluded_classes_can_be_let_in() {
    let mut options = options();
    options.excluded.retain(|class| class != "IfcFlowSegment");
    let cobie = export(&parse("IFC4", HOUSE), &options).expect("exports");
    let names = cells(&cobie, "Component", &["Name"]);
    assert!(names.contains(&vec!["Pipe"]), "{names:?}");
}

#[test]
fn an_ifc2x3_model_has_its_own_attributes() {
    let data = "\
#1=IFCPERSON($,'Doe','Ada',$,$,$,$,(#3));
#3=IFCTELECOMADDRESS($,$,$,$,$,$,('ada@owner.example'),$);
#4=IFCORGANIZATION('OWN','Owner',$,$,$);
#6=IFCPERSONANDORGANIZATION(#1,#4,$);
#7=IFCAPPLICATION(#4,'1','Modeller','M');
#8=IFCOWNERHISTORY(#6,#7,$,.NOCHANGE.,$,$,$,1735027200);
#40=IFCDOORSTYLE('0Cobie0000000000000040',#8,'Door D1',$,$,$,$,$,.SINGLE_SWING_LEFT.,.WOOD.,.F.,.F.);
#41=IFCDOOR('0Cobie0000000000000041',#8,'Door 1',$,$,$,$,$,$,$);
#44=IFCRELDEFINESBYTYPE('0Cobie0000000000000044',#8,$,$,(#41),#40);
#70=IFCCLASSIFICATIONREFERENCE($,'L4','Doors',$);
#71=IFCRELASSOCIATESCLASSIFICATION('0Cobie0000000000000071',#8,$,$,(#40),#70);
#90=IFCTASK('0Cobie0000000000000090',#8,'Oil hinges',$,'Care','M1',$,$,.F.,$);
#94=IFCRELASSIGNSTOPROCESS('0Cobie0000000000000094',#8,$,$,(#40),$,#90,$);
#101=IFCDOCUMENTINFORMATION('DOC-1','Manual',$,(#103),$,$,$,$,$,$,$,$,$,$,$,$,$);
#102=IFCRELASSOCIATESDOCUMENT('0Cobie0000000000000102',#8,$,$,(#41),#101);
#103=IFCDOCUMENTREFERENCE('manual.pdf',$,$);";
    let cobie = made(&parse("IFC2X3", data));
    let get = |sheet, columns: &[&str]| cells(&cobie, sheet, columns);
    assert_eq!(get("Contact", &["OrganizationCode"]), [["OWN"]]);
    assert_eq!(
        get("Type", &["Category", "ExternalObject"]),
        [["L4 : Doors", "IfcDoorStyle"]]
    );
    assert_eq!(
        get("Component", &["TypeName", "ExternalSystem"]),
        [["Door D1", "Modeller"]]
    );
    assert_eq!(get("Job", &["TaskNumber", "Category"]), [["M1", "Care"]]);
    assert_eq!(
        get("Document", &["RowName", "File", "Reference"]),
        [["Door 1", "manual.pdf", "DOC-1"]]
    );
}

#[test]
fn a_release_without_views_is_refused() {
    let refused = export(&parse("IFC4X1", ""), &options());
    assert!(matches!(refused, Err(CobieError::Schema { token }) if token == "IFC4X1"));
}

#[cfg(feature = "sheet-xlsx")]
#[test]
fn the_workbook_is_the_same_each_time() {
    let cobie = made(&parse("IFC4", HOUSE));
    let bytes = cobie.to_xlsx().expect("writes");
    assert_eq!(bytes, cobie.to_xlsx().expect("writes"));
    // The first worksheet is the first sheet.
    let first = ifc::sheet::Sheet::read(&bytes, ifc::sheet::SheetFormat::Xlsx).expect("reads");
    assert_eq!(Some(&first), cobie.sheet("Contact"));
}
