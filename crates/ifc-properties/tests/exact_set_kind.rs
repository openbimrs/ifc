//! A property set and a quantity set of one name on one object (#546).
//!
//! IFC gives `IfcPropertySet` and `IfcElementQuantity` one name space, and
//! models reuse a name across the two. Each question that one of the two
//! sets answers alone has a definite answer; a property both hold stays
//! ambiguous, and two sets of one kind and one name stay refused.

use ifc_model::{Codec, EntityId, Model};
use ifc_properties::{
    exact_properties_of_kind_where, exact_properties_where, exact_property, exact_property_of_kind,
    exact_property_sets_of_kind_where, exact_property_sets_where, ExactPropertyError,
    ExactResolution, ExactSetKind, ExactSource, ExactValue, PropertyIndex,
};

const WALL: EntityId = EntityId(7);
const PSET: EntityId = EntityId(8);
const QSET: EntityId = EntityId(9);

fn parse(data: &str) -> Model {
    let text = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
         FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\n\
         ENDSEC;\nDATA;\n{data}\nENDSEC;\nEND-ISO-10303-21;\n"
    );
    let model = ifc_step::StepCodec
        .read_bytes(text.as_bytes())
        .expect("fixture parses");
    assert!(model.diagnostics().is_empty(), "{:?}", model.diagnostics());
    model
}

/// The issue's repro: `Pset_Same` as a property set holding `Colour` and as
/// a quantity set holding `Length`, plus `extra` records.
fn same_name(extra: &str) -> Model {
    parse(&format!(
        "#7=IFCWALL('0YvctVUKr0kugbFTf53O9L',$,$,$,$,$,$,$,$);
#10=IFCPROPERTYSINGLEVALUE('Colour',$,IFCLABEL('red'),$);
#11=IFCQUANTITYLENGTH('Length',$,$,42.,$);
#8=IFCPROPERTYSET('0YvctVUKr0kugbFTf53O08',$,'Pset_Same',$,(#10));
#9=IFCELEMENTQUANTITY('0YvctVUKr0kugbFTf53O09',$,'Pset_Same',$,$,(#11));
#12=IFCRELDEFINESBYPROPERTIES('0YvctVUKr0kugbFTf53O12',$,$,$,(#7),#8);
#13=IFCRELDEFINESBYPROPERTIES('0YvctVUKr0kugbFTf53O13',$,$,$,(#7),#9);
{extra}"
    ))
}

fn present(result: Result<ExactResolution, ExactPropertyError>) -> ifc_properties::ExactProperty {
    match result {
        Ok(ExactResolution::Present(property)) => property,
        other => panic!("expected a value, got {other:?}"),
    }
}

#[test]
fn each_member_is_answered_by_the_set_that_holds_it() {
    let m = same_name("");
    let colour = present(exact_property(&m, WALL, Some("Pset_Same"), "Colour"));
    assert_eq!(colour.set_id, PSET);
    assert_eq!(colour.set_kind, ExactSetKind::PropertySet);
    assert_eq!(colour.value, ExactValue::Text("red".into()));

    let length = present(exact_property(&m, WALL, Some("Pset_Same"), "Length"));
    assert_eq!(length.set_id, QSET);
    assert_eq!(length.set_kind, ExactSetKind::QuantitySet);
    assert_eq!(length.value, ExactValue::Real(42.0));

    assert_eq!(
        exact_property(&m, WALL, Some("Pset_Same"), "Missing"),
        Ok(ExactResolution::Absent)
    );
}

#[test]
fn enumeration_lists_both_sets_with_their_kinds() {
    let m = same_name("");
    let colour = exact_properties_where(&m, WALL, |s| s == "Pset_Same", |n| n == "Colour")
        .expect("one set holds Colour");
    assert_eq!(colour.len(), 1);
    assert_eq!(colour[0].property.set_kind, ExactSetKind::PropertySet);

    let all = exact_properties_where(&m, WALL, |s| s == "Pset_Same", |_| true).expect("both");
    let kinds: Vec<_> = all
        .iter()
        .map(|e| (e.name.as_ref(), e.property.set_kind))
        .collect();
    assert_eq!(
        kinds,
        [
            ("Colour", ExactSetKind::PropertySet),
            ("Length", ExactSetKind::QuantitySet)
        ]
    );

    let sets = exact_property_sets_where(&m, WALL, |s| s == "Pset_Same").expect("both");
    let listed: Vec<_> = sets
        .iter()
        .map(|s| (s.name.as_ref(), s.set_id, s.kind, s.source))
        .collect();
    assert_eq!(
        listed,
        [
            (
                "Pset_Same",
                PSET,
                ExactSetKind::PropertySet,
                ExactSource::Occurrence
            ),
            (
                "Pset_Same",
                QSET,
                ExactSetKind::QuantitySet,
                ExactSource::Occurrence
            ),
        ]
    );
}

/// `Shared` in both sets: neither may be picked.
fn shared() -> Model {
    parse(
        "#7=IFCWALL('0YvctVUKr0kugbFTf53O9L',$,$,$,$,$,$,$,$);
#14=IFCPROPERTYSINGLEVALUE('Shared',$,IFCLABEL('p'),$);
#15=IFCQUANTITYCOUNT('Shared',$,$,3.,$);
#8=IFCPROPERTYSET('0YvctVUKr0kugbFTf53O08',$,'Pset_Same',$,(#14));
#9=IFCELEMENTQUANTITY('0YvctVUKr0kugbFTf53O09',$,'Pset_Same',$,$,(#15));
#12=IFCRELDEFINESBYPROPERTIES('0YvctVUKr0kugbFTf53O12',$,$,$,(#7),#8);
#13=IFCRELDEFINESBYPROPERTIES('0YvctVUKr0kugbFTf53O13',$,$,$,(#7),#9);",
    )
}

#[test]
fn a_member_both_sets_hold_is_refused_without_a_kind() {
    let m = shared();
    let duplicate = Err(ExactPropertyError::DuplicateMatchingSets {
        source: ExactSource::Occurrence,
        first: PSET,
        second: QSET,
    });
    assert_eq!(
        exact_property(&m, WALL, Some("Pset_Same"), "Shared"),
        duplicate
    );
    assert_eq!(exact_property(&m, WALL, None, "Shared"), duplicate);
    assert!(matches!(
        exact_properties_where(&m, WALL, |_| true, |n| n == "Shared"),
        Err(ExactPropertyError::DuplicateMatchingSets { .. })
    ));
}

#[test]
fn a_kind_filter_reads_only_that_kind() {
    let m = shared();
    let quantity = present(exact_property_of_kind(
        &m,
        WALL,
        ExactSetKind::QuantitySet,
        Some("Pset_Same"),
        "Shared",
    ));
    assert_eq!(quantity.set_id, QSET);
    assert_eq!(quantity.value, ExactValue::Real(3.0));
    let property = present(exact_property_of_kind(
        &m,
        WALL,
        ExactSetKind::PropertySet,
        None,
        "Shared",
    ));
    assert_eq!(property.set_id, PSET);

    let entries =
        exact_properties_of_kind_where(&m, WALL, ExactSetKind::PropertySet, |_| true, |_| true)
            .expect("only the property set is read");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].property.set_id, PSET);

    let sets = exact_property_sets_of_kind_where(&m, WALL, ExactSetKind::QuantitySet, |_| true)
        .expect("one");
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0].set_id, QSET);

    // The index answers as the free functions do.
    let index = PropertyIndex::build(&m);
    assert_eq!(
        index.exact_property_of_kind(WALL, ExactSetKind::QuantitySet, None, "Shared"),
        exact_property_of_kind(&m, WALL, ExactSetKind::QuantitySet, None, "Shared")
    );
    assert_eq!(
        index
            .exact_property_sets_of_kind_where(WALL, ExactSetKind::PropertySet, |_| true)
            .map(|s| s.len()),
        Ok(1)
    );
}

#[test]
fn two_sets_of_one_kind_and_one_name_stay_refused() {
    let m = same_name(
        "#16=IFCPROPERTYSINGLEVALUE('Other',$,IFCLABEL('x'),$);
#17=IFCPROPERTYSET('0YvctVUKr0kugbFTf53O17',$,'Pset_Same',$,(#16));
#18=IFCRELDEFINESBYPROPERTIES('0YvctVUKr0kugbFTf53O18',$,$,$,(#7),#17);",
    );
    let duplicate = ExactPropertyError::DuplicateMatchingSets {
        source: ExactSource::Occurrence,
        first: PSET,
        second: EntityId(17),
    };
    assert_eq!(
        exact_property(&m, WALL, Some("Pset_Same"), "Colour"),
        Err(duplicate.clone())
    );
    assert_eq!(
        exact_property_sets_where(&m, WALL, |s| s == "Pset_Same"),
        Err(duplicate)
    );
    // A kind filter that excludes the duplicated kind reads neither.
    assert_eq!(
        exact_property_sets_of_kind_where(&m, WALL, ExactSetKind::QuantitySet, |_| true)
            .map(|s| s.len()),
        Ok(1)
    );
}
