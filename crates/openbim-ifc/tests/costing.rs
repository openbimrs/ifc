//! Costs from quantities and work from productivity (#489), the expected
//! numbers worked out by hand.
#![cfg(all(feature = "costing", feature = "schema", feature = "step"))]

use ifc::costing::{cost_of, work_of, CostingError, CostingOptions, ItemCost};
use ifc::{Codec, EntityId, Model, StepCodec};

/// Millimetres, but square and cubic metres, as most tools write.
/// Two walls of 10 and 15 m² and one without a quantity set.
const WALLS: &str = "#1=IFCPROJECT('0Costing00000000000001',$,'P',$,$,$,$,$,#2);
#2=IFCUNITASSIGNMENT((#3,#4,#5,#6));
#3=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#4=IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.);
#5=IFCSIUNIT(*,.VOLUMEUNIT.,$,.CUBIC_METRE.);
#6=IFCMONETARYUNIT('EUR');
#7=IFCSIUNIT(*,.AREAUNIT.,.CENTI.,.SQUARE_METRE.);
#10=IFCWALL('0Costing00000000000010',$,'A',$,$,$,$,$,$);
#11=IFCWALL('0Costing00000000000011',$,'B',$,$,$,$,$,$);
#12=IFCWALL('0Costing00000000000012',$,'C',$,$,$,$,$,$);
#13=IFCELEMENTQUANTITY('0Costing00000000000013',$,'Qto_WallBaseQuantities',$,$,(#14));
#14=IFCQUANTITYAREA('NetSideArea',$,$,10.,$);
#15=IFCRELDEFINESBYPROPERTIES('0Costing00000000000015',$,$,$,(#10),#13);
#16=IFCELEMENTQUANTITY('0Costing00000000000016',$,'Qto_WallBaseQuantities',$,$,(#17));
#17=IFCQUANTITYAREA('NetSideArea',$,#7,150000.,$);
#18=IFCRELDEFINESBYPROPERTIES('0Costing00000000000018',$,$,$,(#11),#16);\n";

fn model(release: &str, data: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('','',(''),(''),'','','');\n\
FILE_SCHEMA(('{release}'));\nENDSEC;\nDATA;\n{WALLS}{data}\nENDSEC;\nEND-ISO-10303-21;\n"
    );
    StepCodec.read_bytes(text.as_bytes()).expect("parses")
}

/// Cost item #20 with `values` and `quantities`, assigned to the three walls.
fn item(values: &str, quantities: &str, rest: &str) -> Model {
    let data = format!(
        "#20=IFCCOSTITEM('0Costing00000000000020',$,'Walls',$,$,$,$,{values},{quantities});
#21=IFCRELASSIGNSTOCONTROL('0Costing00000000000021',$,$,$,(#10,#11,#12),$,#20);\n{rest}"
    );
    model("IFC4X3", &data)
}

fn cost(model: &Model) -> Result<ItemCost, CostingError> {
    let options = CostingOptions::new()
        .quantity("NetSideArea")
        .on("2026-12-24");
    cost_of(model, EntityId(20), &options)
}

#[track_caller]
fn assert_total(model: &Model, expected: f64) {
    let total = cost(model).expect("computes").total.expect("a total");
    assert!((total - expected).abs() < 1e-9, "{total} is not {expected}");
}

const PER_M2: &str = "#31=IFCMEASUREWITHUNIT(IFCAREAMEASURE(1.),#4);";

#[test]
fn element_quantities_times_the_unit_costs() {
    let values = format!(
        "#30=IFCCOSTVALUE($,$,IFCMONETARYMEASURE(40.),#31,$,$,'Material',$,$,$);\n{PER_M2}
#32=IFCCOSTVALUE($,$,IFCMONETARYMEASURE(300.),#33,$,$,'Labor',$,$,$);
#33=IFCMEASUREWITHUNIT(IFCAREAMEASURE(10.),#4);
#34=IFCCOSTVALUE($,$,IFCMONETARYMEASURE(2.),$,$,$,'Delivery',$,$,$);"
    );
    let model = item("(#30,#32,#34)", "$", &values);
    let cost = cost(&model).expect("computes");
    let quantity = cost.quantity.as_ref().expect("a quantity");
    // 10 m² and 150,000 cm².
    assert!((quantity.value - 25.0).abs() < 1e-9 && (quantity.si - 25.0).abs() < 1e-9);
    assert_eq!(quantity.quantities, [EntityId(14), EntityId(17)]);
    assert_eq!(
        quantity.without,
        [EntityId(12)],
        "wall C is named, not guessed"
    );
    // 40 a m², 300 per 10 m², and 2 for each of the unit counted in.
    let amounts: Vec<_> = cost.parts.iter().map(|part| part.amount.unwrap()).collect();
    assert!((amounts[0] - 1000.0).abs() < 1e-9 && (amounts[1] - 750.0).abs() < 1e-9);
    assert_total(&model, 1800.0);
}

#[test]
fn own_quantities_come_first_and_are_of_one_type() {
    let value = "#30=IFCCOSTVALUE($,$,IFCMONETARYMEASURE(3.),$,$,$,$,$,$,$);
#40=IFCQUANTITYVOLUME('a',$,$,2.,$);\n#41=IFCQUANTITYVOLUME('b',$,$,5.,$);
#42=IFCQUANTITYCOUNT('c',$,$,5,$);";
    assert_total(&item("(#30)", "(#40,#41)", value), 21.0);
    // Per the unit the quantity states, which the project need not assign.
    let hours = "#30=IFCCOSTVALUE($,$,IFCMONETARYMEASURE(3.),$,$,$,$,$,$,$);
#40=IFCQUANTITYTIME('a',$,#41,2.5,$);
#41=IFCCONVERSIONBASEDUNIT(#42,.TIMEUNIT.,'HOUR',#43);\n#42=IFCDIMENSIONALEXPONENTS(0,0,1,0,0,0,0);
#43=IFCMEASUREWITHUNIT(IFCTIMEMEASURE(3600.),#44);\n#44=IFCSIUNIT(*,.TIMEUNIT.,$,.SECOND.);";
    assert_total(&item("(#30)", "(#40)", hours), 7.5);
    let mixed = cost(&item("(#30)", "(#40,#42)", value));
    assert!(
        matches!(mixed, Err(CostingError::MixedQuantities { .. })),
        "{mixed:?}"
    );
}

#[test]
fn formulas_are_evaluated_where_they_are_defined() {
    let formula = |operator: &str, parts: &str| {
        item(
            "(#30)",
            "(#40)",
            &format!(
                "#30=IFCCOSTVALUE($,$,$,$,$,$,$,$,.{operator}.,({parts}));
#40=IFCQUANTITYCOUNT('n',$,$,1,$);
#50=IFCCOSTVALUE($,$,IFCMONETARYMEASURE(100.),$,$,$,$,$,$,$);
#51=IFCCOSTVALUE($,$,IFCMONETARYMEASURE(40.),$,$,$,$,$,$,$);
#52=IFCCOSTVALUE($,$,IFCRATIOMEASURE(1.19),$,$,$,$,$,$,$);
#53=IFCCOSTVALUE($,$,$,$,$,$,$,$,.ADD.,(#50,#51));
#54=IFCCOSTVALUE($,$,IFCRATIOMEASURE(0.),$,$,$,$,$,$,$);
#55=IFCCOSTVALUE($,$,IFCMONETARYMEASURE(5.),$,'2027-01-01',$,$,$,$,$);"
            ),
        )
    };
    assert_total(&formula("ADD", "#50,#51"), 140.0);
    assert_total(&formula("SUBTRACT", "#50,#51"), 60.0);
    assert_total(&formula("MULTIPLY", "#53,#52"), 166.6);
    assert_total(&formula("DIVIDE", "#50,#52"), 100.0 / 1.19);
    // Not applicable before 2027.
    assert_total(&formula("ADD", "#50,#55"), 100.0);
    for (operator, parts) in [
        ("SUBTRACT", "#50,#51,#51"),
        ("ADD", "#50,#52"),
        ("MULTIPLY", "#50,#51"),
        ("DIVIDE", "#50,#54"),
        ("DIVIDE", "#52,#50"),
        ("MODULO", "#50,#51"),
    ] {
        let refused = cost(&formula(operator, parts));
        let named = matches!(refused, Err(CostingError::Undefined { .. }));
        assert!(named, "{operator} {parts}: {refused:?}");
    }
}

#[test]
fn a_date_is_asked_for_only_when_a_value_has_one() {
    let dated = "#30=IFCCOSTVALUE($,$,IFCMONETARYMEASURE(5.),$,'2026-01-01','2026-06-30',$,$,$,$);
#32=IFCCOSTVALUE($,$,IFCMONETARYMEASURE(6.),$,'2026-07-01',$,$,$,$,$);";
    let model = item("(#30,#32)", "$", dated);
    let none = cost_of(&model, EntityId(20), &CostingOptions::new());
    assert_eq!(
        none,
        Err(CostingError::NeedsDate {
            entity: EntityId(30)
        })
    );
    let on = |day: &str| cost_of(&model, EntityId(20), &CostingOptions::new().on(day));
    assert_eq!(on("2026-06-30").expect("computes").total, Some(5.0));
    assert_eq!(on("2026-07-01").expect("computes").total, Some(6.0));
    assert_eq!(on("2025-01-01").expect("computes").total, None);
}

#[test]
fn an_empty_value_is_the_sum_of_the_nested_costs() {
    let nested = |category: &str| {
        item(
            "(#30)",
            "$",
            &format!(
                "#30=IFCCOSTVALUE($,$,$,$,$,$,{category},$,$,$);
#60=IFCCOSTITEM('0Costing00000000000060',$,'x',$,$,$,$,(#61,#62),(#64));
#61=IFCCOSTVALUE($,$,IFCMONETARYMEASURE(10.),$,$,$,'Material',$,$,$);
#62=IFCCOSTVALUE($,$,IFCMONETARYMEASURE(1.),$,$,$,'Labor',$,$,$);
#63=IFCRELNESTS('0Costing00000000000063',$,$,$,#20,(#60,#65));
#64=IFCQUANTITYCOUNT('n',$,$,3,$);
#65=IFCCOSTITEM('0Costing00000000000065',$,'y',$,$,$,$,(#66),$);
#66=IFCCOSTVALUE($,$,IFCMONETARYMEASURE(7.),$,$,$,'Material',$,$,$);"
            ),
        )
    };
    let total = |category| {
        let model = nested(category);
        cost_of(&model, EntityId(20), &CostingOptions::new())
            .expect("computes")
            .total
    };
    assert_eq!(total("'Material'"), Some(37.0));
    assert_eq!(total("'*'"), Some(40.0));
}

#[test]
fn a_rate_needs_its_own_kind_of_quantity() {
    let rate = format!("#30=IFCCOSTVALUE($,$,IFCMONETARYMEASURE(40.),#31,$,$,$,$,$,$);\n{PER_M2}\n#40=IFCQUANTITYVOLUME('v',$,$,2.,$);");
    let volume = cost(&item("(#30)", "(#40)", &rate));
    assert!(
        matches!(volume, Err(CostingError::Undefined { .. })),
        "{volume:?}"
    );
    let model = item("(#30)", "$", &rate);
    let alone = cost_of(&model, EntityId(20), &CostingOptions::new()).expect("reads");
    assert_eq!((alone.total, alone.parts[0].stated), (None, 40.0));
    let old = cost_of(&model_of_2x3(), EntityId(20), &CostingOptions::new());
    assert!(matches!(old, Err(CostingError::Model(_))), "{old:?}");
    let wrong = cost_of(&model, EntityId(10), &CostingOptions::new());
    assert!(matches!(wrong, Err(CostingError::WrongEntity { .. })));
}

const CREW: &str =
    "#70=IFCLABORRESOURCE('0Costing00000000000070',$,'Bricklayers',$,$,$,$,#71,$,$,$);
#71=IFCRESOURCETIME($,$,$,'PT40H',2.,$,$,$,$,$,$,$,$,$,$,$,$,$);
#72=IFCTASK('0Costing00000000000072',$,'Lay bricks',$,$,$,$,$,$,.F.,$,$,$);
#73=IFCRELASSIGNSTOPROCESS('0Costing00000000000073',$,$,$,(#70),$,#72,$);
#74=IFCRELASSIGNSTOPRODUCT('0Costing00000000000074',$,$,$,(#72),$,#10);
#75=IFCRELASSIGNSTOPRODUCT('0Costing00000000000075',$,$,$,(#72),$,#11);
#76=IFCPROPERTYSET('0Costing00000000000076',$,'EPset_Productivity',$,(#77,#78,#79));
#77=IFCPROPERTYSINGLEVALUE('BaseQuantityConsumed',$,IFCDURATION('PT8H'),$);
#79=IFCPROPERTYSINGLEVALUE('BaseQuantityProducedValue',$,IFCREAL(5.),$);
#80=IFCRELDEFINESBYPROPERTIES('0Costing00000000000080',$,$,$,(#70),#76);\n";

#[test]
fn work_follows_from_productivity() {
    let crew = |name: &str| {
        let name = format!(
            "#78=IFCPROPERTYSINGLEVALUE('BaseQuantityProducedName',$,IFCLABEL('{name}'),$);"
        );
        model("IFC4", &format!("{CREW}{name}"))
    };
    // 25 m² at 5 m² in 8 hours: 40 hours, for two at once 20.
    let work = work_of(&crew("NetSideArea"), EntityId(70)).expect("computes");
    let hour = 3600.0;
    assert!((work.work - 40.0 * hour).abs() < 1e-6, "{}", work.work);
    assert!((work.duration - 20.0 * hour).abs() < 1e-6);
    assert_eq!((work.usage, work.stated_work), (2.0, Some(40.0 * hour)));
    // Wall B alone states cm², the productivity m²: 15 m² are 24 hours.
    let one = CREW.replace("(#72),$,#10)", "(#72),$,#11)");
    let name =
        "#78=IFCPROPERTYSINGLEVALUE('BaseQuantityProducedName',$,IFCLABEL('NetSideArea'),$);";
    let one = work_of(&model("IFC4", &format!("{one}{name}")), EntityId(70)).expect("computes");
    assert!((one.work - 24.0 * hour).abs() < 1e-6, "{}", one.work);
    // Two walls at 5 in 8 hours.
    let count = work_of(&crew("Count"), EntityId(70)).expect("computes");
    assert!((count.work - 3.2 * hour).abs() < 1e-6);
    let nothing = work_of(&crew("GrossVolume"), EntityId(70));
    assert!(matches!(nothing, Err(CostingError::Undefined { .. })));
}

fn model_of_2x3() -> Model {
    model(
        "IFC2X3",
        "#20=IFCCOSTITEM('0Costing00000000000020',$,'Walls',$,$);",
    )
}
