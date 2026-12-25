//! The tools (#801) called exactly as C would call them.

use std::ptr::{null, null_mut};

use openbim_ifc_binding_core::value::Tagged;

use crate::capability_tests::{parse, tape};
use crate::tape::Tape;
use crate::*;

fn house() -> OpenbimIfcModel {
    let path = "../../test/fixtures/synthetic-relations/cascade_ifc4.ifc";
    let path = format!("{}/{path}", env!("CARGO_MANIFEST_DIR"));
    parse(&std::fs::read(path).expect("fixture"))
}

fn run(
    model: OpenbimIfcModel,
    name: &str,
    arguments: &[(&str, Tagged)],
    other: OpenbimIfcModel,
) -> Result<OpenbimIfcToolOutcome, OpenbimIfcStatus> {
    let pairs = arguments.iter();
    let pairs =
        pairs.map(|(name, value)| Tagged::List(vec![Tagged::Text((*name).into()), value.clone()]));
    let input = Tape::encode(&Tagged::List(pairs.collect()));
    let mut outcome = 0;
    // SAFETY: every pointer is valid for the length passed with it.
    let status = unsafe {
        openbim_ifc_v0_1_model_run_tool(
            model,
            name.as_ptr(),
            name.len(),
            input.nodes.as_ptr(),
            input.nodes.len(),
            input.strings.as_ptr(),
            input.strings.len(),
            null(),
            0,
            other,
            &mut outcome,
        )
    };
    match status {
        OpenbimIfcStatus::Ok => Ok(outcome),
        refused => Err(refused),
    }
}

/// The report's fields.
fn report(outcome: OpenbimIfcToolOutcome) -> Vec<Tagged> {
    // SAFETY (closure): the helper's buffers.
    let value = tape(|n, nc, nr, s, sc, sr| unsafe {
        openbim_ifc_v0_1_tool_outcome_report(outcome, n, nc, nr, s, sc, sr)
    });
    match value {
        Ok(Tagged::List(fields)) => fields,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_tool_runs_once_and_its_outcome_outlives_the_model() {
    let model = house();
    let by = Tagged::List([1.0, 2.0, 0.0].map(Tagged::Real).to_vec());
    let outcome = run(model, "move", &[("by", by)], 0).expect("moves");
    let split = run(model, "split", &[], 0).expect("splits");
    assert_eq!(openbim_ifc_v0_1_model_destroy(model), OpenbimIfcStatus::Ok);
    let fields = report(outcome);
    assert_eq!(fields[0], Tagged::Text("move".into()));
    assert_eq!(fields[1], Tagged::Bool(true));

    let Tagged::List(names) = &report(split)[6] else {
        panic!("file names");
    };
    let mut size = 0;
    // SAFETY: a size query with a valid out-pointer.
    let status = unsafe { openbim_ifc_v0_1_tool_outcome_file(split, 0, null_mut(), 0, &mut size) };
    assert_eq!(status, OpenbimIfcStatus::BufferTooSmall);
    let mut data = vec![0; size];
    // SAFETY: `data` holds `size` bytes.
    let status =
        unsafe { openbim_ifc_v0_1_tool_outcome_file(split, 0, data.as_mut_ptr(), size, &mut size) };
    assert_eq!(status, OpenbimIfcStatus::Ok);
    assert!(data.starts_with(b"ISO-10303-21"));
    // SAFETY: as above.
    let status =
        unsafe { openbim_ifc_v0_1_tool_outcome_file(split, names.len(), null_mut(), 0, &mut size) };
    assert_eq!(status, OpenbimIfcStatus::OutOfRange);
    for outcome in [outcome, split] {
        let destroy = openbim_ifc_v0_1_tool_outcome_destroy;
        assert_eq!(destroy(outcome), OpenbimIfcStatus::Ok);
        assert_eq!(destroy(outcome), OpenbimIfcStatus::InvalidHandle);
    }
}

#[test]
fn two_models_go_into_a_tool_and_refusals_have_their_status() {
    let (model, other) = (house(), house());
    let joined = run(model, "merge", &[], other).expect("joins");
    assert_eq!(report(joined)[0], Tagged::Text("merge".into()));
    openbim_ifc_v0_1_tool_outcome_destroy(joined);
    let refused = |name, arguments: &[(&str, Tagged)], other| {
        run(model, name, arguments, other).expect_err("refused")
    };
    use OpenbimIfcStatus as S;
    assert_eq!(refused("merge", &[], model), S::InvalidArgument);
    assert_eq!(refused("merge", &[], 0), S::InvalidValue);
    assert_eq!(refused("fly", &[], 0), S::InvalidValue);
    let speed = [("speed", Tagged::Integer(1))];
    assert_eq!(refused("move", &speed, 0), S::InvalidValue);
    let query = [("include", Tagged::Text("!!".into()))];
    assert_eq!(refused("extract", &query, 0), S::InvalidSelector);
    openbim_ifc_v0_1_model_destroy(model);
    openbim_ifc_v0_1_model_destroy(other);
}
