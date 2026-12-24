//! Patches between copies of a model (#491). `ifc-model` and `ifc-step` check
//! the patch itself; this checks what the hosts see.

use openbim_ifc_binding_core::value::Tagged;
use openbim_ifc_binding_core::IfcModel;

const FILE: &str = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\n\
FILE_NAME('','',(''),(''),'','','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;
#1=IFCCARTESIANPOINT((0.,0.,0.));
#2=IFCCARTESIANPOINT((1.,0.,0.));
#3=IFCCARTESIANPOINT((2.,0.,0.));
ENDSEC;\nEND-ISO-10303-21;\n";

fn model() -> IfcModel {
    IfcModel::parse(FILE.as_bytes()).expect("parses")
}

fn point(x: f64) -> Tagged {
    Tagged::List(vec![Tagged::Real(x), Tagged::Real(5.0), Tagged::Real(0.0)])
}

/// One change, one removal, one addition.
fn edited() -> IfcModel {
    let mut model = model();
    model.set_attribute(2, 0, point(9.0)).expect("sets");
    model.remove(3).expect("removes");
    model
        .add("IFCCARTESIANPOINT", vec![point(7.0)])
        .expect("adds");
    model
}

#[test]
fn a_copy_becomes_the_same_file() {
    let after = edited();
    for touched_only in [false, true] {
        let patch = after.patch_from(&model(), touched_only).expect("writes");
        let mut copy = model();
        copy.set_history_limit(5);
        copy.apply_patch(&patch).expect("fits");
        assert_eq!(copy.write().unwrap(), after.write().unwrap());
        // One undo entry takes all of it back.
        assert_eq!(copy.history().undo, 1);
        copy.undo().expect("undoes");
        assert_eq!(copy.write().unwrap(), model().write().unwrap());
    }
    // Nothing changed, nothing to do.
    let none = model().patch_from(&model(), false).expect("writes");
    let mut copy = model();
    copy.apply_patch(&none).expect("fits");
    assert_eq!(copy.write().unwrap(), model().write().unwrap());
}

#[test]
fn another_version_is_a_mismatch_and_noise_does_not_parse() {
    let whole = edited().patch_from(&model(), false).expect("writes");
    let touched = edited().patch_from(&model(), true).expect("writes");
    let mut other = model();
    other.set_attribute(1, 0, point(3.0)).expect("sets");
    let before = other.write().unwrap();
    let refused = |model: &mut IfcModel, bytes: &[u8]| model.apply_patch(bytes).unwrap_err().code();
    assert_eq!(refused(&mut other, &whole), "patch-mismatch");
    assert_eq!(refused(&mut other, b"no patch"), "parse");
    assert_eq!(refused(&mut other, &whole[..whole.len() / 2]), "parse");
    assert_eq!(other.write().unwrap(), before, "unchanged");
    // #1 is not what the patch touches, so the cheaper one goes on.
    other.apply_patch(&touched).expect("not noticed");
    // Applied already: its base is gone.
    assert_eq!(refused(&mut other, &touched), "patch-mismatch");
}
