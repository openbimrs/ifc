//! Edits of a large model that touch part of it (#598, #599, #601).
//!
//! Each row starts from a model that keeps its indexes, as an editor's does.

use ifc::{
    apply_append, apply_authoring, AppendOptions, AuthorOp, Entity, EntityId, Model,
    RemoveProductOptions, Transaction, Value,
};

use super::{checksum, record_of, stats, walls, Options, Recorder};

pub(crate) const REMOVE: &str = "authoring.remove.tenth";
pub(crate) const REMOVE_PRODUCTS: &str = "authoring.remove.products";
pub(crate) const UNDO_REMOVE: &str = "authoring.undo.remove";
pub(crate) const APPEND: &str = "authoring.append.into_n";
#[cfg(feature = "properties")]
pub(crate) const PROPERTY: &str = "authoring.property_edit.into_n";

/// Materials one append carries; every other one is in the target already.
const APPENDED: usize = 1_000;

/// The commit of a transaction that removes every tenth wall with its
/// entities, spread over the file, and its undo.
pub(crate) fn remove(options: &Options, out: &mut Recorder, workload: &str, walls: usize) {
    let (model, scene) = walls::model(walls);
    model.reverse_index();
    let before = model.len();
    let sum = checksum(&model);
    // The walls follow the scene, thirteen entities each.
    let first = before - walls * walls::ENTITIES_PER_WALL;
    let ids: Vec<EntityId> = model
        .ids()
        .skip(first)
        .enumerate()
        .filter(|(n, _)| (n / walls::ENTITIES_PER_WALL).is_multiple_of(10))
        .map(|(_, id)| id)
        .collect();
    assert!(model.contains(scene.storey) && !ids.contains(&scene.storey));
    let removed = ids.len();
    let commit = |m: &mut Model| {
        let mut tx = Transaction::new(m);
        for id in &ids {
            tx.remove(*id);
        }
        tx.commit_reversible(m)
    };
    if super::wanted(options, REMOVE) {
        eprintln!("{workload}: remove");
        let samples = stats::time(
            out.plan,
            || model.clone(),
            |mut m| {
                let applied = commit(&mut m);
                (m, applied)
            },
            |(m, applied)| {
                assert!(applied.is_ok());
                assert_eq!(m.len(), before - removed);
            },
        );
        out.push(record_of(workload, REMOVE, before, samples, None, sum));
    }
    if super::wanted(options, UNDO_REMOVE) {
        eprintln!("{workload}: undo the removal");
        let mut after = model.clone();
        let (_, inverse) = commit(&mut after).expect("the walls are removed");
        let samples = stats::time(
            out.plan,
            || (after.clone(), inverse.clone()),
            |(mut m, inverse)| {
                let undone = inverse.apply(&mut m);
                (m, undone)
            },
            |(m, undone)| {
                assert!(undone.is_ok());
                assert_eq!(m.len(), before);
            },
        );
        inverse.apply(&mut after).expect("undoes");
        assert_eq!(checksum(&after), sum, "undo restores the model");
        out.push(record_of(workload, UNDO_REMOVE, before, samples, None, sum));
    }
}

/// One `RemoveProduct` per tenth wall in one batch. The walls share the
/// storey, its placement and the context.
pub(crate) fn remove_products(out: &mut Recorder, workload: &str, walls: usize) {
    eprintln!("{workload}: remove products");
    let schema = ifc::schema::ifc4x3();
    let (model, _) = walls::model(walls);
    model.reverse_index();
    let before = model.len();
    let ops: Vec<AuthorOp> = model
        .ids_of_type("IFCWALL")
        .iter()
        .step_by(10)
        .map(|wall| AuthorOp::RemoveProduct {
            product: *wall,
            options: RemoveProductOptions::default(),
        })
        .collect();
    let samples = stats::time(
        out.plan,
        || model.clone(),
        |mut m| {
            let applied = apply_authoring(&mut m, schema, &ops, 9);
            (m, applied)
        },
        |(m, applied)| {
            assert!(applied.is_ok(), "{applied:?}");
            assert!(m.len() < before);
        },
    );
    let sum = checksum(&model);
    out.push(record_of(
        workload,
        REMOVE_PRODUCTS,
        before,
        samples,
        None,
        sum,
    ));
}

fn materials(names: impl Iterator<Item = String>) -> (Model, Vec<EntityId>) {
    let mut model = Model::new();
    walls::scene(&mut model);
    let ids = names
        .map(|name| {
            model.push(Entity::new(
                "IFCMATERIAL",
                vec![Value::Text(name.into()), Value::Null, Value::Null],
            ))
        })
        .collect();
    (model, ids)
}

/// One append of [`APPENDED`] materials into a model of `n`.
pub(crate) fn append(out: &mut Recorder, workload: &str, n: usize) {
    eprintln!("{workload}: append");
    let schema = ifc::schema::ifc4x3();
    let (target, _) = materials((0..n).map(|i| format!("m{i}")));
    target.reverse_index();
    let shared = |i: usize| i.is_multiple_of(2);
    let (source, roots) = materials((0..APPENDED).map(|i| {
        if shared(i) {
            // Spread over the target.
            format!("m{}", i * n / APPENDED)
        } else {
            format!("new{i}")
        }
    }));
    let new = (0..APPENDED).filter(|i| !shared(*i)).count();
    let before = target.len();
    let samples = stats::time(
        out.plan,
        || target.clone(),
        |mut m| {
            let applied = apply_append(
                &mut m,
                schema,
                &source,
                schema,
                &roots,
                &AppendOptions::new(),
                7,
            );
            (m, applied)
        },
        |(m, applied)| {
            assert!(applied.is_ok());
            assert_eq!(m.len(), before + new, "the shared materials are reused");
        },
    );
    out.push(record_of(
        workload,
        APPEND,
        before,
        samples,
        None,
        checksum(&target),
    ));
}

/// One property set on one wall of `walls`, as an editor's next edit.
#[cfg(feature = "properties")]
pub(crate) fn property(out: &mut Recorder, workload: &str, walls: usize) {
    use ifc::{apply_property_edits, Inverse, PropertyEdit};
    eprintln!("{workload}: one property edit");
    let (mut model, _) = walls::model(walls);
    model.header_mut().schema = vec!["IFC4X3_ADD2".to_owned()];
    model.reverse_index();
    let wall = model.ids_of_type("IFCWALL")[walls / 2];
    let edit = [PropertyEdit::set(
        wall,
        "Bench_Set",
        "Mark",
        Value::Typed {
            type_name: "IFCLABEL".into(),
            value: Box::new(Value::Text("x".into())),
        },
    )];
    let entities = model.len();
    let sum = checksum(&model);
    let model = std::cell::RefCell::new(&mut model);
    let samples = stats::time(
        out.plan,
        || (),
        |()| {
            Inverse::record(&mut model.borrow_mut(), |m| {
                apply_property_edits(m, &edit, 8)
            })
        },
        |(applied, inverse)| {
            assert!(applied.is_ok(), "{applied:?}");
            inverse
                .clone()
                .apply(&mut model.borrow_mut())
                .expect("it undoes");
        },
    );
    out.push(record_of(workload, PROPERTY, entities, samples, None, sum));
}
