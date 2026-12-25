//! Removing a product with what it solely owns, and purging what nothing
//! uses (#478), over one model in IFC2X3, IFC4 and IFC4X3.
//!
//! `test/fixtures/synthetic-relations/cascade_*.ifc`, the same ids in the
//! three releases (IFC2X3 adds `IfcPresentationStyleAssignment`s #300 and
//! #301 between the styled items and the surface style, and connects the
//! port with `IfcRelConnectsPortToElement` where the others nest it):
//!
//! ```text
//! #20 Wall A      placement #21 (rotated a quarter turn), body #24..#28,
//!                 styled by #33; own pset #64 (#65), shared pset #61 (#62,
//!                 with Wall B), typed by #66 (with Wall B), material
//!                 usage #73 (#74) of layer set #72, classified by #78 (#79)
//! #40 Wall B      shares #61, #66, the layer set #72, the style #34 and the
//!                 layer #80 with Wall A
//! #81, #92        openings voiding Wall A (#91, #96), placed relative to #21
//! #100 Door 1     fills #81 (#109), placed relative to #82, typed by #111,
//!                 whose representation map #112 its mapped item #106 maps
//! #130 Window 1   fills #92 (#134), placed relative to #93, typed by #135
//! #150 Pipe       with its port #154 (#158), placed relative to #151
//! #170..#172      a profile nothing uses; #173 a property set nothing uses
//! ```

#![cfg(all(
    feature = "step",
    feature = "author",
    feature = "validate",
    feature = "ifc2x3",
    feature = "ifc4",
    feature = "ifc4x3"
))]

use ifc::{
    apply_authoring, stage_authoring, AuthorOp, AuthoringFailure, Codec, Entity, EntityId,
    KeepReason, Model, PurgeOptions, RemovalReport, RemoveProductOptions, Schema, SchemaVersion,
    StepCodec, Value,
};

const FIXTURES: [(&str, SchemaVersion); 3] = [
    ("cascade_ifc2x3.ifc", SchemaVersion::Ifc2x3),
    ("cascade_ifc4.ifc", SchemaVersion::Ifc4),
    ("cascade_ifc4x3.ifc", SchemaVersion::Ifc4x3),
];

fn read(name: &str) -> Model {
    let path = format!(
        "{}/../../test/fixtures/synthetic-relations/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    StepCodec
        .read_path(std::path::Path::new(&path))
        .unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn each_release(mut check: impl FnMut(&str, Model, &'static Schema)) {
    for (name, version) in FIXTURES {
        let model = read(name);
        let schema = ifc::schema::for_version(version).expect("bundled");
        assert_valid(name, &model, schema);
        check(name, model, schema);
    }
}

/// The model has no validation error.
fn assert_valid(what: &str, model: &Model, schema: &Schema) {
    let report = ifc::validate::validate(model, schema);
    let errors: Vec<String> = report
        .sorted()
        .iter()
        .filter(|finding| finding.severity == ifc::validate::Severity::Error)
        .map(|finding| {
            format!(
                "{}: {} at {:?}",
                finding.rule, finding.message, finding.path
            )
        })
        .collect();
    assert!(errors.is_empty(), "{what}:\n  {}", errors.join("\n  "));
    assert!(model.dangling_references().is_empty(), "{what}: dangling");
}

fn remove_product(product: u64, options: RemoveProductOptions) -> AuthorOp {
    AuthorOp::RemoveProduct {
        product: EntityId(product),
        options,
    }
}

/// Apply `ops` and return the report of each.
fn apply(model: &mut Model, schema: &Schema, ops: &[AuthorOp]) -> Vec<RemovalReport> {
    let outcome = apply_authoring(model, schema, ops, 478).expect("applies");
    outcome.reports.into_iter().map(Option::unwrap).collect()
}

fn refusal(model: &mut Model, schema: &Schema, op: AuthorOp) -> AuthoringFailure {
    let before = model.revision();
    let error = apply_authoring(model, schema, &[op], 478).expect_err("refused");
    assert_eq!(model.revision(), before, "a refusal leaves the model alone");
    *error.failure
}

fn removed(report: &RemovalReport) -> Vec<u64> {
    report.removed.iter().map(|entity| entity.id.0).collect()
}

fn kept(report: &RemovalReport, id: u64) -> (KeepReason, Vec<u64>) {
    let entity = report
        .kept
        .iter()
        .find(|entity| entity.id.0 == id)
        .unwrap_or_else(|| panic!("#{id} is not reported as kept: {:#?}", report.kept));
    (
        entity.reason,
        entity.users.iter().map(|user| user.0).collect(),
    )
}

fn refs(model: &Model, id: u64, slot: usize) -> Vec<u64> {
    let mut found = Vec::new();
    model.get(EntityId(id)).expect("present").attributes[slot]
        .for_each_ref(&mut |target| found.push(target.0));
    found
}

fn reals(model: &Model, id: u64) -> Vec<f64> {
    model.get(EntityId(id)).expect("present").attributes[0]
        .as_list()
        .expect("a list")
        .iter()
        .map(|value| value.as_f64().expect("a number"))
        .collect()
}

fn rebase() -> RemoveProductOptions {
    RemoveProductOptions::new().rebase_placements(true)
}

#[test]
fn a_wall_goes_with_its_openings_and_what_it_alone_owns() {
    each_release(|name, mut model, schema| {
        // The door and the window are placed relative to the openings,
        // which are relative to the wall: nothing is removed without
        // re-basing them.
        assert_eq!(
            refusal(
                &mut model,
                schema,
                remove_product(20, RemoveProductOptions::new())
            ),
            AuthoringFailure::PlacementHasDependents {
                placement: EntityId(82),
                dependents: vec![EntityId(101)],
            },
            "{name}"
        );

        let report = &apply(&mut model, schema, &[remove_product(20, rebase())])[0];
        let mut expected = vec![
            20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 32, 33, 63, 64, 65, 73, 74, 79, 81, 82, 83,
            84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 102, 103, 109, 132, 133, 134,
        ];
        if name.contains("2x3") {
            expected.push(300);
        }
        assert_eq!(removed(report), expected, "{name}");
        assert_eq!(report.rebased, vec![EntityId(101), EntityId(131)], "{name}");
        assert_eq!(
            report.detached,
            [19, 62, 67, 80].map(EntityId).to_vec(),
            "{name}"
        );

        // Shared data stays, and says who shares it.
        assert_eq!(kept(report, 61), (KeepReason::Shared, vec![62]), "{name}");
        assert_eq!(kept(report, 9).0, KeepReason::Shared, "{name}");
        assert_eq!(
            kept(report, 31),
            (KeepReason::Shared, vec![46, 115]),
            "{name}"
        );
        assert_eq!(kept(report, 18).0, KeepReason::Shared, "{name}");
        let style_user = if name.contains("2x3") { 301 } else { 50 };
        assert_eq!(
            kept(report, 34),
            (KeepReason::Shared, vec![style_user]),
            "{name}"
        );
        // Objects of their own and definitions are never cascaded into.
        for object in [66, 100, 130] {
            assert_eq!(
                kept(report, object).0,
                KeepReason::RelatedObject,
                "{name} #{object}"
            );
        }
        for definition in [5, 11, 72, 78] {
            assert_eq!(
                kept(report, definition).0,
                KeepReason::Definition,
                "{name} #{definition}"
            );
        }

        // The shared property set now defines Wall B alone; the type and
        // the layer keep Wall B; the storey keeps the door and the window.
        assert_eq!(refs(&model, 62, 4), vec![40], "{name}");
        assert_eq!(refs(&model, 67, 4), vec![40], "{name}");
        assert_eq!(refs(&model, 80, 2), vec![45], "{name}");
        assert_eq!(refs(&model, 19, 4), vec![40, 100, 130, 150], "{name}");

        // The door and the window did not move: re-based onto the storey
        // with the wall's quarter turn and the openings' offsets composed.
        assert_eq!(refs(&model, 101, 0), vec![18], "{name}");
        let door_axes = refs(&model, 101, 1)[0];
        let door = model.get(EntityId(door_axes)).unwrap();
        let point = door.attributes[0].as_ref_id().unwrap().0;
        assert_eq!(reals(&model, point), vec![0.5, 1.0, 0.0], "{name}");
        let axis = door.attributes[1].as_ref_id().unwrap().0;
        let ref_direction = door.attributes[2].as_ref_id().unwrap().0;
        assert_eq!(reals(&model, axis), vec![0.0, 0.0, 1.0], "{name}");
        assert_eq!(reals(&model, ref_direction), vec![0.0, 1.0, 0.0], "{name}");
        let window_axes = refs(&model, 131, 1)[0];
        let window_point = model.get(EntityId(window_axes)).unwrap().attributes[0]
            .as_ref_id()
            .unwrap()
            .0;
        assert_eq!(reals(&model, window_point), vec![1.0, 3.0, 1.0], "{name}");

        assert_valid(name, &model, schema);
    });
}

#[test]
fn a_door_goes_and_its_types_representation_maps_stay() {
    each_release(|name, mut model, schema| {
        let report = &apply(
            &mut model,
            schema,
            &[remove_product(100, RemoveProductOptions::new())],
        )[0];
        assert_eq!(
            removed(report),
            vec![100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 120],
            "{name}"
        );
        assert_eq!(kept(report, 112), (KeepReason::Shared, vec![111]), "{name}");
        assert_eq!(kept(report, 111).0, KeepReason::RelatedObject, "{name}");
        assert_eq!(kept(report, 81).0, KeepReason::RelatedObject, "{name}");
        for map in [111, 112, 113, 114, 115] {
            assert!(model.get(EntityId(map)).is_some(), "{name} #{map}");
        }
        assert_valid(name, &model, schema);
    });
}

#[test]
fn a_type_with_occurrences_is_refused_unless_they_are_untyped() {
    each_release(|name, mut model, schema| {
        assert_eq!(
            refusal(
                &mut model,
                schema,
                remove_product(66, RemoveProductOptions::new())
            ),
            AuthoringFailure::TypeHasOccurrences {
                type_object: EntityId(66),
                occurrences: vec![EntityId(20), EntityId(40)],
            },
            "{name}"
        );
        let report = &apply(
            &mut model,
            schema,
            &[remove_product(
                66,
                RemoveProductOptions::new().untype_occurrences(true),
            )],
        )[0];
        // The type, its relationship and its own property set.
        assert_eq!(removed(report), vec![66, 67, 68, 69], "{name}");
        assert!(ifc::type_of(&model, schema, EntityId(20))
            .unwrap()
            .is_none());

        // A type with representation maps its occurrence still maps: the
        // maps stay, shared with the mapped item.
        let report = &apply(
            &mut model,
            schema,
            &[remove_product(
                111,
                RemoveProductOptions::new().untype_occurrences(true),
            )],
        )[0];
        assert_eq!(removed(report), vec![111, 120], "{name}");
        assert_eq!(kept(report, 112), (KeepReason::Shared, vec![106]), "{name}");
        assert_valid(name, &model, schema);
    });
}

#[test]
fn a_pipe_goes_with_its_port() {
    each_release(|name, mut model, schema| {
        let report = &apply(
            &mut model,
            schema,
            &[remove_product(150, RemoveProductOptions::new())],
        )[0];
        assert_eq!(
            removed(report),
            vec![150, 151, 152, 153, 154, 155, 156, 157, 158],
            "{name}"
        );
        assert_valid(name, &model, schema);
    });
}

#[test]
fn only_products_and_type_objects_are_removed_this_way() {
    each_release(|name, mut model, schema| {
        assert!(
            matches!(
                refusal(
                    &mut model,
                    schema,
                    remove_product(61, RemoveProductOptions::new())
                ),
                AuthoringFailure::NotA { .. }
            ),
            "{name}"
        );
        assert_eq!(
            refusal(
                &mut model,
                schema,
                remove_product(9999, RemoveProductOptions::new())
            ),
            AuthoringFailure::MissingEntity(EntityId(9999)),
            "{name}"
        );
    });
}

#[test]
fn a_purge_dry_run_reports_and_changes_nothing() {
    each_release(|name, model, schema| {
        let staged = stage_authoring(&model, schema, &[AuthorOp::Purge(PurgeOptions::new())], 478)
            .expect("stages");
        let report = staged.reports[0].as_ref().expect("a report");
        assert_eq!(removed(report), vec![170, 171, 172], "{name}");
        assert!(model.get(EntityId(170)).is_some());

        // By class, a property set is an IfcRoot: kept unless asked.
        let staged = stage_authoring(
            &model,
            schema,
            &[AuthorOp::Purge(
                PurgeOptions::new().classes(["IfcPropertySet"]),
            )],
            478,
        )
        .expect("stages");
        let report = staged.reports[0].as_ref().expect("a report");
        assert!(report.removed.is_empty(), "{name}");
        assert_eq!(kept(report, 173).0, KeepReason::Protected, "{name}");
    });
}

#[test]
fn a_purge_removes_what_nothing_uses() {
    each_release(|name, mut model, schema| {
        let reports = apply(
            &mut model,
            schema,
            &[
                AuthorOp::Purge(
                    PurgeOptions::new()
                        .classes(["ifcpropertyset"])
                        .include_roots(true),
                ),
                AuthorOp::Purge(PurgeOptions::new()),
            ],
        );
        assert_eq!(removed(&reports[0]), vec![173], "{name}");
        assert_eq!(removed(&reports[1]), vec![170, 171, 172, 174], "{name}");
        assert_valid(name, &model, schema);

        // Both walls gone: their material and classification are unused
        // definitions now, which the cascade keeps and the purge takes.
        let reports = apply(
            &mut model,
            schema,
            &[
                remove_product(20, rebase()),
                remove_product(40, rebase()),
                AuthorOp::Purge(PurgeOptions::new()),
            ],
        );
        assert_eq!(kept(&reports[1], 72).0, KeepReason::Definition, "{name}");
        let purged = removed(&reports[2]);
        for orphan in [70, 71, 72, 77, 78] {
            assert!(purged.contains(&orphan), "{name}: #{orphan} in {purged:?}");
        }
        assert!(!purged.contains(&5), "{name}: the owner history is used");
        assert_valid(name, &model, schema);
    });
}

#[test]
fn a_purge_refuses_an_unknown_class() {
    each_release(|name, mut model, schema| {
        assert!(
            matches!(
                refusal(
                    &mut model,
                    schema,
                    AuthorOp::Purge(PurgeOptions::new().classes(["IfcNoSuchThing"]))
                ),
                AuthoringFailure::UnknownEntity { .. }
            ),
            "{name}"
        );
    });
}

#[test]
fn a_cascade_sees_what_the_batch_did_before_it() {
    each_release(|name, mut model, schema| {
        // A product the batch creates, then removes: nothing is left.
        let before = model.len();
        let outcome = apply_authoring(
            &mut model,
            schema,
            &[
                AuthorOp::Placement {
                    relative_to: Some(EntityId(18)),
                    location: [1.0, 2.0, 3.0],
                    axes: None,
                },
                AuthorOp::Product {
                    type_name: "IfcWall".into(),
                    container: Some(EntityId(14)),
                    attributes: vec![("Name".into(), Value::Text("Temporary".into()))],
                    placement: Some(ifc::authoring_handle(0)),
                    type_object: Some(EntityId(66)),
                    owner_history: Some(EntityId(5)),
                },
                AuthorOp::RemoveProduct {
                    product: ifc::authoring_handle(1),
                    options: RemoveProductOptions::new(),
                },
            ],
            478,
        )
        .expect("applies");
        assert_eq!(model.len(), before, "{name}");
        let report = outcome.reports[2].as_ref().unwrap();
        assert_eq!(report.detached, vec![EntityId(67)], "{name}");
        let typing = model.get(EntityId(67)).unwrap();
        let slot = schema
            .attributes(&typing.type_name)
            .iter()
            .position(|attribute| attribute.name == "RelatedObjects")
            .unwrap();
        assert_eq!(
            typing.attributes[slot],
            Value::List(vec![Value::Ref(EntityId(20)), Value::Ref(EntityId(40))]),
            "{name}"
        );
        assert_eq!(
            // The product joined the type's existing relationship (#534),
            // so no typing relationship goes with it.
            report.removed.len(),
            5,
            "{name}"
        );
        assert_valid(name, &model, schema);
    });
}

/// `material_definitions` (#569): what only the product uses goes down to the
/// materials, with what describes them and a profile the body shares with the
/// material; what anything else uses stays, a library's material included.
#[test]
fn material_definitions_go_with_their_last_product_when_asked() {
    let beams = |library: &str| {
        let text = format!(
            "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
             FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'P',$,$,$,$,(#2),#3);
#2=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#4,$);
#3=IFCUNITASSIGNMENT((#5));
#4=IFCAXIS2PLACEMENT3D(#6,$,$);
#5=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);
#6=IFCCARTESIANPOINT((0.,0.,0.));
#7=IFCDIRECTION((0.,0.,1.));
#10=IFCBEAM('1YvctVUKr0kugbFTf53O10',$,'A',$,$,$,#12,$,$);
#12=IFCPRODUCTDEFINITIONSHAPE($,$,(#13));
#13=IFCSHAPEREPRESENTATION(#2,'Body','SweptSolid',(#14));
#14=IFCEXTRUDEDAREASOLID(#15,$,#7,3.);
#15=IFCRECTANGLEPROFILEDEF(.AREA.,'P',$,0.1,0.2);
#20=IFCBEAM('1YvctVUKr0kugbFTf53O20',$,'B',$,$,$,$,$,$);
#30=IFCMATERIALPROFILESETUSAGE(#31,5,$);
#31=IFCMATERIALPROFILESET('S',$,(#32,#33),$);
#32=IFCMATERIALPROFILE('own',$,#40,#15,$,$);
#33=IFCMATERIALPROFILE('shared',$,#41,#15,$,$);
#34=IFCRELASSOCIATESMATERIAL('3YvctVUKr0kugbFTf53O34',$,$,$,(#10),#30);
#40=IFCMATERIAL('Steel',$,$);
#41=IFCMATERIAL('Paint',$,$);
#42=IFCRELASSOCIATESMATERIAL('3YvctVUKr0kugbFTf53O42',$,$,$,(#20),#41);
#50=IFCMATERIALPROPERTIES('Pset_MaterialCommon',$,(#51),#40);
#51=IFCPROPERTYSINGLEVALUE('MassDensity',$,IFCMASSDENSITYMEASURE(7850.),$);
#60=IFCMATERIALDEFINITIONREPRESENTATION($,$,(#61),#40);
#61=IFCSTYLEDREPRESENTATION(#2,'Style','Material',(#62));
#62=IFCSTYLEDITEM($,(#63),$);
#63=IFCSURFACESTYLE('grey',.BOTH.,(#64));
#64=IFCSURFACESTYLESHADING(#65,0.);
#65=IFCCOLOURRGB($,0.5,0.5,0.5);
{library}
ENDSEC;\nEND-ISO-10303-21;\n"
        );
        StepCodec.read_bytes(text.as_bytes()).expect("parses")
    };
    let schema = ifc::schema::ifc4();
    let with = RemoveProductOptions::new().material_definitions(true);

    let mut model = beams("");
    let report = apply(&mut model, schema, &[remove_product(10, with)]).remove(0);
    assert_eq!(
        removed(&report),
        [7, 10, 12, 13, 14, 15, 30, 31, 32, 33, 34, 40, 50, 51, 60, 61, 62, 63, 64, 65]
    );
    assert_eq!(kept(&report, 41), (KeepReason::Shared, vec![42]));
    assert!(model.dangling_references().is_empty());

    // Off, every definition stays, and with it the profile it names.
    let mut model = beams("");
    let report = apply(
        &mut model,
        schema,
        &[remove_product(10, RemoveProductOptions::new())],
    )
    .remove(0);
    assert_eq!(removed(&report), [7, 10, 12, 13, 14, 30, 34]);
    assert_eq!(kept(&report, 31).0, KeepReason::Definition);

    // The library names the steel: it stays with what describes it.
    let mut model = beams(
        "#70=IFCEXTERNALREFERENCERELATIONSHIP($,$,#71,(#40));
#71=IFCLIBRARYREFERENCE($,'steel','Steel',$,$,$);",
    );
    let report = apply(&mut model, schema, &[remove_product(10, with)]).remove(0);
    assert_eq!(
        removed(&report),
        [7, 10, 12, 13, 14, 15, 30, 31, 32, 33, 34]
    );
    assert_eq!(kept(&report, 40), (KeepReason::Shared, vec![70]));
    for id in [40, 50, 60, 70] {
        assert!(model.get(EntityId(id)).is_some(), "#{id}");
    }
}

/// Removing products together (#473) leaves what removing them one by one in
/// a batch does, for every subset, and each shared relationship once.
#[test]
fn products_go_together_as_they_go_one_by_one() {
    const PRODUCTS: [u64; 5] = [20, 40, 100, 130, 150];
    let options = RemoveProductOptions::new().rebase_placements(true);
    each_release(|name, model, schema| {
        let survivors = |left: &Model| -> Vec<(u64, String)> {
            // Ids the file has: re-basing creates placements of its own.
            model
                .ids()
                .filter_map(|id| Some((id.0, left.get(id)?.type_name.to_string())))
                .collect()
        };
        for subset in 1u32..1 << PRODUCTS.len() {
            let chosen: Vec<u64> = PRODUCTS
                .iter()
                .enumerate()
                .filter(|(bit, _)| subset & 1 << bit != 0)
                .map(|(_, id)| *id)
                .collect();
            let (mut single, mut together) = (model.clone(), model.clone());
            let ops: Vec<_> = chosen
                .iter()
                .map(|id| remove_product(*id, options))
                .collect();
            apply(&mut single, schema, &ops);
            let products = chosen.iter().copied().map(EntityId).collect();
            let op = AuthorOp::RemoveProducts { products, options };
            let reports = apply(&mut together, schema, &[op]);
            assert_eq!(
                survivors(&together),
                survivors(&single),
                "{name}: {chosen:?}"
            );
            assert_valid(&format!("{name}: {chosen:?}"), &together, schema);
            for id in &chosen {
                assert!(removed(&reports[0]).contains(id), "{name}: {chosen:?}");
            }
        }
    });
}

/// A type goes together with every object it types, and not without one.
#[test]
fn a_type_goes_with_all_its_occurrences() {
    let options = RemoveProductOptions::new().rebase_placements(true);
    each_release(|name, mut model, schema| {
        let op = |ids: &[u64]| AuthorOp::RemoveProducts {
            products: ids.iter().copied().map(EntityId).collect(),
            options,
        };
        let failure = refusal(&mut model, schema, op(&[20, 66]));
        assert!(
            matches!(&failure, AuthoringFailure::TypeHasOccurrences { occurrences, .. }
                if *occurrences == [EntityId(40)]),
            "{name}: {failure:?}"
        );
        apply(&mut model, schema, &[op(&[20, 40, 66])]);
        assert!(model.get(EntityId(66)).is_none(), "{name}");
        assert_valid(name, &model, schema);
    });
}

/// The last member of a group takes the group with it in IFC2X3, which has no
/// group without members, and leaves it elsewhere (#535).
#[test]
fn an_emptied_group_goes_where_the_release_allows_none() {
    for (name, version) in [
        ("selector_ifc2x3.ifc", SchemaVersion::Ifc2x3),
        ("selector_ifc4.ifc", SchemaVersion::Ifc4),
        ("selector_ifc4x3.ifc", SchemaVersion::Ifc4x3),
    ] {
        let mut model = read(name);
        let schema = ifc::schema::for_version(version).expect("bundled");
        assert_valid(name, &model, schema);
        // The door #28 is all of the group #65, by #66.
        let report = apply(&mut model, schema, &[remove_product(28, rebase())]).remove(0);
        assert!(removed(&report).contains(&66), "{name}");
        let strict = version == SchemaVersion::Ifc2x3;
        assert_eq!(removed(&report).contains(&65), strict, "{name}");
        assert_eq!(model.get(EntityId(65)).is_none(), strict, "{name}");
        if !strict {
            assert_eq!(kept(&report, 65).0, KeepReason::RelatedObject);
        }
        assert_valid(name, &model, schema);

        // A copy of the door does not copy the group.
        let mut model = read(name);
        let copy = AuthorOp::CopyProduct {
            product: EntityId(28),
            options: ifc::CopyProductOptions::new(),
        };
        apply_authoring(&mut model, schema, &[copy], 535).expect("copies");
        assert_eq!(model.ids_of_type("IFCGROUP").len(), 1, "{name}");
        assert_valid(name, &model, schema);
    }
}

/// Projections and, in IFC4X3, surface features are of exactly one element, so
/// they go with it (#535).
#[test]
fn features_on_an_element_go_with_it() {
    each_release(|name, mut model, schema| {
        let strict = name.contains("ifc4x3");
        let owner = if name.contains("ifc2x3") {
            model.ids_of_type("IFCOWNERHISTORY").first().copied()
        } else {
            None
        };
        let mut add = |type_name: &str, gid: &str, ends: &[(&str, Value)]| {
            let mut values = vec![Value::Null; schema.attribute_count(type_name)];
            let names = schema.attribute_names(type_name);
            let slot = |name: &str| names.iter().position(|n| *n == name).expect("declared");
            values[0] = Value::Text(gid.into());
            values[1] = owner.map_or(Value::Null, Value::Ref);
            for (name, value) in ends {
                values[slot(name)] = value.clone();
            }
            model.push(Entity::new(type_name.to_ascii_uppercase(), values))
        };
        let host = ("RelatingElement", Value::Ref(EntityId(20)));
        let projection = add("IfcProjectionElement", "1PvctVUKr0kugbFTf53O01", &[]);
        let mut features = vec![projection];
        features.push(add(
            "IfcRelProjectsElement",
            "1PvctVUKr0kugbFTf53O02",
            &[
                host.clone(),
                ("RelatedFeatureElement", Value::Ref(projection)),
            ],
        ));
        if strict {
            let mark = add("IfcSurfaceFeature", "1PvctVUKr0kugbFTf53O03", &[]);
            features.push(mark);
            features.push(add(
                "IfcRelAdheresToElement",
                "1PvctVUKr0kugbFTf53O04",
                &[
                    host,
                    (
                        "RelatedSurfaceFeatures",
                        Value::List(vec![Value::Ref(mark)]),
                    ),
                ],
            ));
        }
        assert_valid(name, &model, schema);
        let report = apply(&mut model, schema, &[remove_product(20, rebase())]).remove(0);
        for feature in features {
            assert!(removed(&report).contains(&feature.0), "{name}: {feature}");
        }
        assert_valid(name, &model, schema);
    });
}
