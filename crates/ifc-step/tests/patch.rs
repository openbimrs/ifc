//! Patches between versions of a model (#708): applied to the first, a patch
//! gives the bytes of the second, for every fixture and for random edits; and
//! a patch that does not fit is refused with the model untouched.

use std::path::{Path, PathBuf};

use ifc_model::{
    BaseCheck, Codec, Entity, EntityId, Fingerprint, Inverse, Model, ModelPatch, PatchError, Value,
};
use ifc_step::{read_patch, write_patch, PatchTextError, StepCodec};

fn fixtures() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("readable").flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "ifc") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/fixtures");
    walk(&root, &mut out);
    out.sort();
    assert!(out.len() > 40, "{}", out.len());
    out
}

fn bytes(model: &Model) -> Vec<u8> {
    StepCodec.write_bytes(model).expect("writes")
}

/// xorshift: the same edits on every run.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % limit.max(1) as u64).expect("small")
    }
}

/// Edits of every kind the model has.
fn edit(model: &mut Model, random: &mut Random, times: usize) {
    for _ in 0..times {
        let ids: Vec<EntityId> = model.ids().collect();
        if ids.is_empty() {
            model.push(Entity::new("IFCWALL", vec![Value::Null]));
            continue;
        }
        let id = ids[random.below(ids.len())];
        match random.below(8) {
            0 => {
                model.remove(id);
            }
            1 => {
                let some: Vec<EntityId> = (0..3).map(|_| ids[random.below(ids.len())]).collect();
                model.remove_many(&some);
            }
            2 => {
                let text = Value::Text(format!("n'eu \u{e9} {}", random.below(99)).into());
                model.push(Entity::new("IFCLABELLED", vec![text, Value::Ref(id)]));
            }
            3 => {
                #[allow(clippy::cast_precision_loss)]
                let number = random.below(1000) as f64 / 7.0;
                model.set_attribute(id, 0, Value::Real(number));
            }
            4 => {
                model.retype(id, "IFCSLAB");
            }
            5 => {
                // Taken out and put back at the end: the same id elsewhere.
                if let Some(entity) = model.remove(id) {
                    model.insert(id, entity);
                }
            }
            6 => {
                model.header_mut().name = format!("version {}", random.below(99));
            }
            _ => {
                model.insert(id, Entity::new("IFCDOOR", vec![Value::Integer(-3)]));
            }
        }
    }
}

/// Through the text form and onto a fresh copy of the base.
#[track_caller]
fn carry(what: &str, patch: &ModelPatch, base: &Model, target: &Model) -> Model {
    let text = write_patch(patch).unwrap_or_else(|error| panic!("{what}: {error}"));
    let read = read_patch(&text).unwrap_or_else(|error| panic!("{what}: {error}"));
    assert_eq!(&read, patch, "{what}");
    // As another process has it: read from the base's bytes.
    let mut copy = StepCodec.read_bytes(&bytes(base)).expect("reads");
    copy.apply_patch(&read)
        .unwrap_or_else(|error| panic!("{what}: {error}"));
    assert!(bytes(&copy) == bytes(target), "{what}: other bytes");
    // Ids are never given back, so an unrelated base may be further on.
    assert_eq!(
        copy.next_id(),
        base.next_id().max(target.next_id()),
        "{what}"
    );
    // Type lists are those of a read of the result.
    let fresh = StepCodec.read_bytes(&bytes(target)).expect("reads");
    for (name, _) in fresh.type_histogram() {
        assert_eq!(
            copy.ids_of_type(name),
            fresh.ids_of_type(name),
            "{what}: {name}"
        );
    }
    copy
}

#[test]
fn a_patch_makes_the_first_version_the_second_byte_for_byte() {
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    for path in fixtures() {
        let Ok(base) = StepCodec.read_path(&path) else {
            continue; // the hostile ones
        };
        for times in [0, 1, 7, 40] {
            let what = format!("{} after {times} edits", path.display());
            let mut model = base.clone();
            let ((), inverse) = Inverse::record(&mut model, |m| edit(m, &mut random, times));
            let revision = model.revision();
            for check in [BaseCheck::Whole, BaseCheck::Touched] {
                let between = ModelPatch::between(&base, &model, check);
                carry(&what, &between, &base, &model);
                let recorded = ModelPatch::recorded(&mut model, &inverse, check).expect("current");
                assert_eq!(recorded, between, "{what}");
            }
            assert_eq!(model.revision(), revision, "{what}: only looked at");
        }
    }
}

/// Two versions that share no history, one of them in another order.
#[test]
fn any_two_models_have_a_patch() {
    let paths = fixtures();
    let read: Vec<Model> = paths
        .iter()
        .filter_map(|path| StepCodec.read_path(path).ok())
        .take(12)
        .collect();
    for pair in read.windows(2) {
        let patch = ModelPatch::between(&pair[0], &pair[1], BaseCheck::Whole);
        carry("unrelated", &patch, &pair[0], &pair[1]);
        let mut reversed = Model::new();
        reversed.header_mut().clone_from(pair[0].header());
        let ids: Vec<EntityId> = pair[0].ids().collect();
        for id in ids.into_iter().rev() {
            reversed.insert(id, pair[0].get(id).expect("present").clone());
        }
        let patch = ModelPatch::between(&pair[0], &reversed, BaseCheck::Whole);
        carry("reversed", &patch, &pair[0], &reversed);
    }
    let empty = Model::new();
    let patch = ModelPatch::between(&empty, &read[0], BaseCheck::Whole);
    carry("from nothing", &patch, &empty, &read[0]);
    let patch = ModelPatch::between(&read[0], &empty, BaseCheck::Whole);
    let mut copy = read[0].clone();
    copy.apply_patch(&patch).expect("applies");
    assert!(copy.is_empty());
}

fn small() -> (Model, Model) {
    let mut base = Model::new();
    for name in ["A", "B", "C", "D"] {
        base.push(Entity::new("IFCWALL", vec![Value::Text(name.into())]));
    }
    let mut next = base.clone();
    next.set_attribute(EntityId(2), 0, Value::Text("B2".into()));
    next.remove(EntityId(3));
    next.push(Entity::new("IFCDOOR", vec![Value::Ref(EntityId(2))]));
    (base, next)
}

#[test]
fn a_small_change_is_a_small_patch() {
    let (base, next) = small();
    let patch = ModelPatch::between(&base, &next, BaseCheck::Touched);
    assert_eq!(
        (patch.removed.len(), patch.changed.len(), patch.placed.len()),
        (1, 1, 1)
    );
    let text = String::from_utf8(write_patch(&patch).expect("writes")).expect("UTF-8");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "IFC-PATCH 1");
    assert!(
        lines[1].starts_with("base 4 ") && lines[1].ends_with(" -"),
        "{text}"
    );
    assert_eq!(lines[2], "floor 5");
    assert!(lines.contains(&"place 5 4 -"), "{text}");
    // Pinned, and computed apart from this crate: FNV-1a over `E`, the type's
    // length and text, the attribute count, `s`, the text's length and text.
    let wall = base.get(EntityId(1)).expect("present");
    assert_eq!(
        Fingerprint::of_entity(wall).to_string(),
        "c88d26bbf0129bfcbe90ddc5fa153f57"
    );
}

#[test]
fn a_patch_that_does_not_fit_is_refused_and_changes_nothing() {
    let (base, next) = small();
    let whole = ModelPatch::between(&base, &next, BaseCheck::Whole);
    let touched = ModelPatch::between(&base, &next, BaseCheck::Touched);
    let refused = |model: &Model, patch: &ModelPatch| {
        let mut copy = model.clone();
        let error = copy.apply_patch(patch).expect_err("refused");
        assert_eq!(copy.revision(), model.revision());
        assert!(bytes(&copy) == bytes(model));
        error
    };
    // Applied twice.
    assert!(matches!(
        refused(&next, &whole),
        PatchError::Record(_) | PatchError::Missing(_)
    ));
    let with = |change: &dyn Fn(&mut Model)| {
        let mut model = base.clone();
        change(&mut model);
        model
    };
    let other = with(&|m| drop(m.set_attribute(EntityId(2), 0, Value::Null)));
    assert_eq!(refused(&other, &touched), PatchError::Record(EntityId(2)));
    let elsewhere = with(&|m| drop(m.set_attribute(EntityId(1), 0, Value::Null)));
    assert_eq!(refused(&elsewhere, &whole), PatchError::Model);
    // The cheaper check says it does not see that one.
    assert!(elsewhere.clone().apply_patch(&touched).is_ok());
    let named = with(&|m| m.header_mut().name = "x".into());
    assert_eq!(refused(&named, &touched), PatchError::Header);
    let fewer = with(&|m| drop(m.remove(EntityId(1))));
    assert_eq!(
        refused(&fewer, &touched),
        PatchError::EntityCount {
            expected: 4,
            found: 3
        }
    );
    let taken = with(&|m| {
        m.remove(EntityId(1));
        m.push(Entity::new("IFCSLAB", Vec::new()));
    });
    assert_eq!(refused(&taken, &touched), PatchError::Occupied(EntityId(5)));

    // A patch that contradicts itself.
    let mut twice = touched.clone();
    twice.removed.push(twice.removed[0]);
    assert_eq!(refused(&base, &twice), PatchError::Malformed(EntityId(3)));
    let mut nowhere = touched.clone();
    nowhere.placed[0].after = Some(EntityId(3));
    assert_eq!(refused(&base, &nowhere), PatchError::Malformed(EntityId(5)));
    let mut itself = touched;
    itself.placed[0].after = Some(EntityId(5));
    assert_eq!(refused(&base, &itself), PatchError::Malformed(EntityId(5)));
}

/// One undoable change, however much it does.
#[test]
fn applying_a_patch_can_be_undone() {
    let (base, next) = small();
    let patch = ModelPatch::between(&base, &next, BaseCheck::Whole);
    let mut model = base.clone();
    let (result, inverse) = Inverse::record(&mut model, |m| m.apply_patch(&patch));
    result.expect("applies");
    assert!(bytes(&model) == bytes(&next));
    inverse.apply(&mut model).expect("current");
    assert!(bytes(&model) == bytes(&base));
    assert_eq!(model.next_id(), base.next_id());
}

#[test]
fn a_text_that_is_no_patch_is_refused_by_line() {
    let (base, next) = small();
    let text = write_patch(&ModelPatch::between(&base, &next, BaseCheck::Whole)).expect("writes");
    let text = String::from_utf8(text).expect("UTF-8");
    let read = |text: &str| read_patch(text.as_bytes()).expect_err("refused");
    assert_eq!(read("ISO-10303-21;"), PatchTextError::NotAPatch);
    assert_eq!(
        read(&text.replacen("PATCH 1", "PATCH 2", 1)),
        PatchTextError::Version("2".into())
    );
    for (from, to, line) in [
        ("floor 5", "floor five", 3),
        ("floor 5", "ceiling 5", 3),
        ("floor 5", "floor 5\nfloor 5", 4),
        ("place 5 4 -", "place 5 4", 6),
        ("remove 3 ", "remove 3 00", 4),
    ] {
        let found = read(&text.replacen(from, to, 1));
        assert!(
            matches!(found, PatchTextError::Line { line: at, .. } if at == line),
            "{to}: {found:?}"
        );
    }
    assert_eq!(
        read(&text.replacen("place 5 4 -\n", "", 1)),
        PatchTextError::Record(EntityId(5))
    );
    assert_eq!(
        read(&text.replacen("#5=IFCDOOR", "#6=IFCDOOR", 1)),
        PatchTextError::Record(EntityId(5))
    );
    let cut = &text[..text.find("ISO-").expect("a STEP part")];
    assert!(matches!(read(cut), PatchTextError::Line { .. }));
    assert!(matches!(
        read(&text.replace("END-ISO-10303-21;", "")),
        PatchTextError::Records(_)
    ));
}
