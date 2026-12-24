//! Cost schedules as tables (#476): a table in, worked out, and out again.
#![cfg(all(feature = "cost-sheet", feature = "schema", feature = "step"))]

use ifc::cost_sheet::{export, import, CostSheetError, CostSheetNote, CostSheetOptions};
use ifc::costing::CostingOptions;
use ifc::sheet::{Sheet, SheetFormat};
use ifc::{Codec, Model, StepCodec};

/// Three walls: two with a `NetSideArea`, of 10 and 15 m², and a slab.
fn model(release: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\n\
FILE_SCHEMA(('{release}'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0Costing00000000000001',$,'P',$,$,$,$,$,#2);
#2=IFCUNITASSIGNMENT((#3,#4,#5));
#3=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#4=IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.);
#5=IFCSIUNIT(*,.VOLUMEUNIT.,$,.CUBIC_METRE.);
#10=IFCWALL('0Costing00000000000010',$,'A',$,$,$,$,$,$);
#11=IFCWALL('0Costing00000000000011',$,'B',$,$,$,$,$,$);
#12=IFCWALL('0Costing00000000000012',$,'C',$,$,$,$,$,$);
#13=IFCELEMENTQUANTITY('0Costing00000000000013',$,'Qto_WallBaseQuantities',$,$,(#14));
#14=IFCQUANTITYAREA('NetSideArea',$,$,10.,$);
#15=IFCRELDEFINESBYPROPERTIES('0Costing00000000000015',$,$,$,(#10),#13);
#16=IFCELEMENTQUANTITY('0Costing00000000000016',$,'Qto_WallBaseQuantities',$,$,(#17));
#17=IFCQUANTITYAREA('NetSideArea',$,$,15.,$);
#18=IFCRELDEFINESBYPROPERTIES('0Costing00000000000018',$,$,$,(#11),#16);
ENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

fn table(text: &str) -> Sheet {
    Sheet::read(text.as_bytes(), SheetFormat::Csv).expect("reads")
}

const TABLE: &str = "\
Index,Identification,Name,Unit,Quantity,Query,Property,Material Cost,Labor Cost,Value,Total
1,01,Shell,,,,,,,,2077.5
2,01.1,Masonry,m2,,IfcWall,NetSideArea,40,30,,1750
2,01.2,Mortar,sack,12,,,,,7.5,90
2,01.3,Foreman,h,2.5,,,,95,,237.5
1,02,Permit,,,,,,,500,500
";

fn options() -> CostSheetOptions {
    CostSheetOptions::new("Estimate", 11).predefined_type("ESTIMATE")
}

#[test]
fn a_table_becomes_a_schedule_and_a_table_again() {
    for release in ["IFC4", "IFC4X3_ADD2"] {
        let mut model = model(release);
        let made = import(&mut model, &table(TABLE), &options()).expect("imports");
        // Wall C has no area, so the row counts too little: said, not hidden.
        let [CostSheetNote::WithoutQuantity { row: 3, elements }] = &made.notes[..] else {
            panic!("{:?}", made.notes);
        };
        assert_eq!(elements.len(), 1);
        assert_eq!(made.items.len(), 5);
        let report = ifc::validate::validate_declared(&model).expect("validates");
        assert!(report.is_conformant(), "{:?}", report.findings());

        let options = CostingOptions::new();
        let (sheet, notes) = export(&model, made.schedule, &options).expect("exports");
        assert_eq!(notes, []);
        let bytes = sheet.write(SheetFormat::Csv).expect("writes");
        let text = String::from_utf8(bytes)
            .expect("text")
            .replace("\r\n", "\n");
        assert_eq!(
            text,
            "\
Index,Identification,Name,Description,Unit,Quantity,Query,Property,Material Cost,Labor Cost,Value,Total
1,01,Shell,,,,,,,,,2077.5
2,01.1,Masonry,,m²,25,\"0Costing00000000000010, 0Costing00000000000011, 0Costing00000000000012\",NetSideArea,40,30,,1750
2,01.2,Mortar,,sack,12,,,,,7.5,90
2,01.3,Foreman,,h,2.5,,,,95,,237.5
1,02,Permit,,,,,,,,500,500
"
        );
        // And in again: the same totals.
        let again = import(&mut model, &sheet, &CostSheetOptions::new("Again", 12));
        let again = again.expect("imports");
        assert!(matches!(
            again.notes[..],
            [CostSheetNote::WithoutQuantity { .. }]
        ));
        let (second, _) = export(&model, again.schedule, &options).expect("exports");
        assert_eq!(second, sheet);
    }
}

#[test]
fn costs_follow_the_elements() {
    let mut model = model("IFC4");
    let made = import(&mut model, &table(TABLE), &options()).expect("imports");
    model.set_attribute(ifc::EntityId(14), 3, ifc::Value::Real(20.0));
    let (sheet, _) = export(&model, made.schedule, &CostingOptions::new()).expect("exports");
    assert_eq!(sheet.rows[1].last().map(String::as_str), Some("2450"));
}

#[test]
fn a_stated_total_is_checked_and_a_strange_column_named() {
    let mut model = model("IFC4");
    let sheet = table("Index,Name,Value,Total,Colour\n1,Permit,500,510,red\n");
    let made = import(&mut model, &sheet, &options()).expect("imports");
    let name = "Colour".to_owned();
    let total = CostSheetNote::TotalDiffers {
        row: 2,
        stated: 510.0,
        computed: Some(500.0),
    };
    assert_eq!(made.notes, [CostSheetNote::UnknownColumn { name }, total]);
}

#[test]
fn a_decimal_comma_is_read_only_when_said() {
    let sheet = Sheet::new(
        ["Index", "Name", "Value"].map(str::to_owned).to_vec(),
        vec![["1", "Permit", "1234,5"].map(str::to_owned).to_vec()],
    );
    let mut model = model("IFC4");
    let refused = import(&mut model, &sheet, &options());
    assert!(
        matches!(refused, Err(CostSheetError::Cell { row: 2, .. })),
        "{refused:?}"
    );
    let made = import(&mut model, &sheet, &options().decimal_comma(true)).expect("imports");
    let (out, _) = export(&model, made.schedule, &CostingOptions::new()).expect("exports");
    assert_eq!(out.rows[0].last().map(String::as_str), Some("1234.5"));
}

#[test]
fn what_cannot_be_read_is_refused_and_the_model_stays() {
    let mut model = model("IFC4");
    let before = StepCodec.write_bytes(&model).expect("writes");
    for (text, column) in [
        ("Index,Name\n1,a\n3,b\n", "Index"),
        ("Index,Name\nx,a\n", "Index"),
        ("Index,Name,Value\n1,a,1 000\n", "Value"),
        ("Index,Name,Query\n1,a,IfcWall\n", "Query"),
        ("Index,Name,Query,Property\n1,a,IfcDoor,Width\n", "Query"),
        ("Index,Name,Query,Property\n1,a,IfcWall,Width\n", "Property"),
        (
            "Index,Name,Query,Property,Unit\n1,a,IfcWall,NetSideArea,m3\n",
            "Unit",
        ),
    ] {
        let refused = import(&mut model, &table(text), &options()).expect_err("refused");
        let named = matches!(&refused, CostSheetError::Cell { column: c, .. } if c == column);
        assert!(named, "{text}: {refused}");
    }
    let missing = import(&mut model, &table("Name\na\n"), &options());
    assert!(matches!(
        missing,
        Err(CostSheetError::MissingColumn { name: "Index" })
    ));
    let twice = import(&mut model, &table("Index,Name,name\n1,a,b\n"), &options());
    assert!(matches!(twice, Err(CostSheetError::DuplicateColumn { .. })));
    assert!(StepCodec.write_bytes(&model).expect("writes") == before);
    let no_schedule = export(&model, ifc::EntityId(10), &CostingOptions::new());
    assert!(matches!(
        no_schedule,
        Err(CostSheetError::NoSchedule { .. })
    ));
}
