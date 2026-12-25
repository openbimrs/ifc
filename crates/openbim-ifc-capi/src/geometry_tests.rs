//! Boundary tests for the geometry exports (#328), called exactly as C
//! would call them: the placement tape is the core's records, and a mesh
//! set hands out the core's arrays, refusals typed per product.

use std::ptr::{null, null_mut};

use openbim_ifc_binding_core::record::to_records;
use openbim_ifc_binding_core::value::Tagged;
use openbim_ifc_binding_core::{IfcModel, Record};

use crate::capability_tests::{parse, tape};
use crate::*;

fn fixture() -> Vec<u8> {
    std::fs::read(format!(
        "{}/../../test/fixtures/synthetic-bindings/binding_geometry.ifc",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
}

fn list(records: Vec<Record>) -> Tagged {
    Tagged::List(records.iter().map(Record::to_tagged).collect())
}

#[test]
fn placements_cross_as_the_core_records() {
    let bytes = fixture();
    let core = IfcModel::parse(&bytes).unwrap();
    let model = parse(&bytes);
    let mut count = usize::MAX;
    let count_out: *mut usize = &mut count;
    // SAFETY (closure): null ids with count 0 select every product; the
    // buffers are the helper's; `count` outlives every call.
    let all = tape(|n, nc, nr, s, sc, sr| unsafe {
        openbim_ifc_v0_1_model_product_placements(model, null(), 0, count_out, n, nc, nr, s, sc, sr)
    })
    .unwrap();
    assert_eq!(count, 4);
    assert_eq!(
        all,
        list(to_records(&core.product_placements(None).unwrap()))
    );

    let ids = [65u64];
    // SAFETY (closure): `ids` holds one id and outlives every call.
    let one = tape(|n, nc, nr, s, sc, sr| unsafe {
        openbim_ifc_v0_1_model_product_placements(
            model,
            ids.as_ptr(),
            ids.len(),
            count_out,
            n,
            nc,
            nr,
            s,
            sc,
            sr,
        )
    })
    .unwrap();
    assert_eq!(count, 1);
    assert_eq!(
        one,
        list(to_records(&core.product_placements(Some(&ids)).unwrap()))
    );

    // A count with no ids is a misuse, not "every product".
    // SAFETY: the out-pointer is valid; no buffer is written.
    let status = unsafe {
        openbim_ifc_v0_1_model_product_placements(
            model,
            null(),
            2,
            count_out,
            null_mut(),
            0,
            &mut 0,
            null_mut(),
            0,
            &mut 0,
        )
    };
    assert_eq!(status, OpenbimIfcStatus::NullPointer);
    assert_eq!(openbim_ifc_v0_1_model_destroy(model), OpenbimIfcStatus::Ok);
}

#[cfg(feature = "mesh")]
#[test]
fn a_mesh_set_hands_out_the_core_arrays() {
    use openbim_ifc_binding_core::ToRecord;

    let bytes = fixture();
    let core = IfcModel::parse(&bytes)
        .unwrap()
        .product_meshes(None)
        .unwrap();
    let model = parse(&bytes);
    let mut meshes = 0;
    // SAFETY: valid out-pointer; null ids select every product.
    let status = unsafe { openbim_ifc_v0_1_model_product_meshes(model, null(), 0, &mut meshes) };
    assert_eq!(status, OpenbimIfcStatus::Ok);
    // The set owns its data: it outlives the model.
    assert_eq!(openbim_ifc_v0_1_model_destroy(model), OpenbimIfcStatus::Ok);

    let mut count = 0;
    let count_out: *mut usize = &mut count;
    // SAFETY (closure): the helper's buffers; `count` outlives every call.
    let records = tape(|n, nc, nr, s, sc, sr| unsafe {
        openbim_ifc_v0_1_meshes_records(meshes, count_out, n, nc, nr, s, sc, sr)
    })
    .unwrap();
    assert_eq!(count, core.len());
    assert_eq!(
        records,
        Tagged::List(core.iter().map(|m| m.to_record().to_tagged()).collect())
    );

    for (index, mesh) in core.iter().enumerate() {
        let mut need = 0;
        // SAFETY: the size query, then a buffer of the size it reported.
        let positions = unsafe {
            let _ = openbim_ifc_v0_1_meshes_positions(meshes, index, null_mut(), 0, &mut need);
            let mut buffer = vec![0f32; need];
            let status = openbim_ifc_v0_1_meshes_positions(
                meshes,
                index,
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut need,
            );
            assert_eq!(status, OpenbimIfcStatus::Ok);
            buffer
        };
        assert_eq!(positions, mesh.positions);
        // SAFETY: as above.
        let indices = unsafe {
            let _ = openbim_ifc_v0_1_meshes_indices(meshes, index, null_mut(), 0, &mut need);
            let mut buffer = vec![0u32; need];
            let status = openbim_ifc_v0_1_meshes_indices(
                meshes,
                index,
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut need,
            );
            assert_eq!(status, OpenbimIfcStatus::Ok);
            buffer
        };
        assert_eq!(indices, mesh.indices);
    }
    assert!(!core[0].indices.is_empty(), "the wall meshes");
    assert_eq!(core[3].refusal.as_ref().unwrap().code, "unsupported");

    let mut need = 0;
    // SAFETY: valid out-pointer, no buffer.
    let status =
        unsafe { openbim_ifc_v0_1_meshes_positions(meshes, core.len(), null_mut(), 0, &mut need) };
    assert_eq!(status, OpenbimIfcStatus::OutOfRange);
    assert_eq!(
        openbim_ifc_v0_1_meshes_destroy(meshes),
        OpenbimIfcStatus::Ok
    );
    assert_eq!(
        openbim_ifc_v0_1_meshes_destroy(meshes),
        OpenbimIfcStatus::InvalidHandle
    );
}

/// The core's records with the feature, its refusal without; an unknown flag is
/// refused either way.
#[test]
fn measures_are_the_core_records() {
    let bytes = fixture();
    let core = IfcModel::parse(&bytes).unwrap();
    let model = parse(&bytes);
    let mut count = 0;
    let count_out: *mut usize = &mut count;
    // SAFETY (closure): null ids with count 0 select every product; the
    // buffers are the helper's; `count` outlives every call.
    let read = |flags| {
        tape(|n, nc, nr, s, sc, sr| unsafe {
            openbim_ifc_v0_1_model_product_measures(
                model,
                null(),
                0,
                flags,
                count_out,
                n,
                nc,
                nr,
                s,
                sc,
                sr,
            )
        })
    };
    for (flags, net) in [(0, false), (OPENBIM_IFC_MEASURE_NET, true)] {
        match core.product_measures(None, net) {
            Ok(records) => assert_eq!(read(flags).unwrap(), list(to_records(&records))),
            Err(_) => assert_eq!(read(flags), Err(OpenbimIfcStatus::FeatureDisabled)),
        }
    }
    assert_eq!(read(2), Err(OpenbimIfcStatus::InvalidValue));
}

/// A plan of the fixture: the core's records with the feature, its refusal
/// without; a null plane and an unknown flag are refused either way.
#[test]
fn sections_are_the_core_records() {
    use openbim_ifc_binding_core::SectionPlane;
    let bytes = fixture();
    let core = IfcModel::parse(&bytes).unwrap();
    let model = parse(&bytes);
    let mut count = 0;
    let count_out: *mut usize = &mut count;
    let plan = [0.0, 0.0, 4.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0_f64];
    // SAFETY (closure): `plane` is null or nine numbers; null ids with count 0
    // select every product; the buffers are the helper's.
    let read = |plane: *const f64, flags| {
        tape(|n, nc, nr, s, sc, sr| unsafe {
            openbim_ifc_v0_1_model_product_sections(
                model,
                plane,
                null(),
                0,
                flags,
                count_out,
                n,
                nc,
                nr,
                s,
                sc,
                sr,
            )
        })
    };
    for (flags, net) in [(0, false), (OPENBIM_IFC_SECTION_NET, true)] {
        let found = read(plan.as_ptr(), flags);
        match core.product_sections(&SectionPlane::horizontal(4.0), None, net) {
            Ok(records) => assert_eq!(found.unwrap(), list(to_records(&records))),
            Err(_) => assert_eq!(found, Err(OpenbimIfcStatus::FeatureDisabled)),
        }
    }
    assert_eq!(read(null(), 0), Err(OpenbimIfcStatus::NullPointer));
    assert_eq!(read(plan.as_ptr(), 2), Err(OpenbimIfcStatus::InvalidValue));
}

/// An unknown flag, and the applied one alone, are refused in every build; with
/// the feature the set hands out the core's records and arrays (#700).
#[test]
fn a_layer_set_hands_out_the_core_layers() {
    let bytes = std::fs::read(format!(
        "{}/../../test/fixtures/synthetic-layers/material_layers.ifc",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture");
    let model = parse(&bytes);
    let mut layers = 0;
    // SAFETY: null ids select every product; the out-pointer is valid.
    let mut compile = |flags| unsafe {
        openbim_ifc_v0_1_model_product_layer_meshes(model, null(), 0, flags, &mut layers)
    };
    assert_eq!(compile(4), OpenbimIfcStatus::InvalidValue);
    assert_eq!(
        compile(OPENBIM_IFC_LAYERS_REFERENCE_ONLY_APPLIED),
        OpenbimIfcStatus::InvalidValue
    );
    let status = compile(OPENBIM_IFC_LAYERS_NET);
    let core = IfcModel::parse(&bytes).unwrap();
    let Ok(core) = core.product_layer_meshes(None, true, false) else {
        assert_eq!(status, OpenbimIfcStatus::FeatureDisabled);
        assert_eq!(layers, 0);
        return;
    };
    assert_eq!(status, OpenbimIfcStatus::Ok);
    let mut count = 0;
    let count_out: *mut usize = &mut count;
    // SAFETY (closure): the helper's buffers; `count` outlives every call.
    let records = tape(|n, nc, nr, s, sc, sr| unsafe {
        openbim_ifc_v0_1_layers_records(layers, count_out, n, nc, nr, s, sc, sr)
    });
    assert_eq!(count, core.len());
    assert_eq!(records.unwrap(), list(to_records(&core)));
    let wall = core.iter().position(|product| product.id == 36).unwrap();
    assert_eq!(core[wall].layers.len(), 4);
    let mut positions = vec![0f32; core[wall].positions.len()];
    let mut indices = vec![0u32; core[wall].indices.len()];
    let mut need = 0;
    // SAFETY: the buffers have the capacities passed.
    unsafe {
        assert_eq!(
            openbim_ifc_v0_1_layers_positions(
                layers,
                wall,
                positions.as_mut_ptr(),
                positions.len(),
                &mut need
            ),
            OpenbimIfcStatus::Ok
        );
        assert_eq!(need, positions.len());
        assert_eq!(
            openbim_ifc_v0_1_layers_indices(
                layers,
                wall,
                indices.as_mut_ptr(),
                indices.len(),
                &mut need
            ),
            OpenbimIfcStatus::Ok
        );
        assert_eq!(need, indices.len());
        assert_eq!(
            openbim_ifc_v0_1_layers_indices(layers, count, std::ptr::null_mut(), 0, &mut need),
            OpenbimIfcStatus::OutOfRange
        );
    }
    assert_eq!(
        (&positions, &indices),
        (&core[wall].positions, &core[wall].indices)
    );
    assert_eq!(
        openbim_ifc_v0_1_layers_destroy(layers),
        OpenbimIfcStatus::Ok
    );
    assert_eq!(
        openbim_ifc_v0_1_layers_destroy(layers),
        OpenbimIfcStatus::InvalidHandle
    );
}

#[cfg(feature = "mesh")]
#[test]
fn a_curve_set_hands_out_the_core_polylines() {
    use openbim_ifc_binding_core::ToRecord;

    let bytes = fixture();
    let core = IfcModel::parse(&bytes)
        .unwrap()
        .product_curves(None, "Axis")
        .unwrap();
    let model = parse(&bytes);
    let axis = "Axis";
    let mut curves = 0;
    // SAFETY: valid out-pointer and text; null ids select every product.
    let status = unsafe {
        openbim_ifc_v0_1_model_product_curves(
            model,
            null(),
            0,
            axis.as_ptr(),
            axis.len(),
            &mut curves,
        )
    };
    assert_eq!(status, OpenbimIfcStatus::Ok);

    let mut count = 0;
    let count_out: *mut usize = &mut count;
    // SAFETY (closure): the helper's buffers; `count` outlives every call.
    let records = tape(|n, nc, nr, s, sc, sr| unsafe {
        openbim_ifc_v0_1_curves_records(curves, count_out, n, nc, nr, s, sc, sr)
    })
    .unwrap();
    assert_eq!(count, core.len());
    assert_eq!(
        records,
        Tagged::List(core.iter().map(|c| c.to_record().to_tagged()).collect())
    );
    for (index, product) in core.iter().enumerate() {
        let mut need = 0;
        // SAFETY: the size query, then a buffer of the size it reported.
        let positions = unsafe {
            let _ = openbim_ifc_v0_1_curves_positions(curves, index, null_mut(), 0, &mut need);
            let mut buffer = vec![0f32; need];
            let status = openbim_ifc_v0_1_curves_positions(
                curves,
                index,
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut need,
            );
            assert_eq!(status, OpenbimIfcStatus::Ok);
            buffer
        };
        assert_eq!(positions, product.positions);
    }
    assert_eq!(core[0].polylines.len(), 1, "the wall's axis");

    // An unknown name is refused as a whole, with no handle written.
    let mut none = 0;
    let bad = "Centreline";
    // SAFETY: as above.
    let status = unsafe {
        openbim_ifc_v0_1_model_product_curves(model, null(), 0, bad.as_ptr(), bad.len(), &mut none)
    };
    assert_eq!(status, OpenbimIfcStatus::InvalidValue);
    assert_eq!(none, 0);

    // Meshes of a named representation: an Axis has none.
    let mut meshes = 0;
    // SAFETY: as above.
    let status = unsafe {
        openbim_ifc_v0_1_model_product_meshes_for(
            model,
            null(),
            0,
            axis.as_ptr(),
            axis.len(),
            &mut meshes,
        )
    };
    assert_eq!(status, OpenbimIfcStatus::Ok);
    assert_eq!(
        openbim_ifc_v0_1_meshes_destroy(meshes),
        OpenbimIfcStatus::Ok
    );

    assert_eq!(openbim_ifc_v0_1_model_destroy(model), OpenbimIfcStatus::Ok);
    assert_eq!(
        openbim_ifc_v0_1_curves_destroy(curves),
        OpenbimIfcStatus::Ok
    );
    assert_eq!(
        openbim_ifc_v0_1_curves_destroy(curves),
        OpenbimIfcStatus::InvalidHandle
    );
}

#[cfg(feature = "mesh")]
#[test]
fn meshes_come_from_the_contexts_asked_for() {
    let bytes = fixture();
    let core = IfcModel::parse(&bytes).unwrap();
    let model = parse(&bytes);
    let read = |contexts: &[&str]| {
        let text = contexts.concat();
        let lens: Vec<usize> = contexts.iter().map(|name| name.len()).collect();
        let mut meshes = 0;
        // SAFETY: valid out-pointer, texts and lengths; null ids select every
        // product.
        let status = unsafe {
            openbim_ifc_v0_1_model_product_meshes_in(
                model,
                null(),
                0,
                "Body".as_ptr(),
                4,
                text.as_ptr(),
                lens.as_ptr(),
                lens.len(),
                &mut meshes,
            )
        };
        if status != OpenbimIfcStatus::Ok {
            return Err(status);
        }
        let mut count = 0;
        let count_out: *mut usize = &mut count;
        // SAFETY (closure): the helper's buffers; `count` outlives every call.
        let records = tape(|n, nc, nr, s, sc, sr| unsafe {
            openbim_ifc_v0_1_meshes_records(meshes, count_out, n, nc, nr, s, sc, sr)
        });
        assert_eq!(
            openbim_ifc_v0_1_meshes_destroy(meshes),
            OpenbimIfcStatus::Ok
        );
        records
    };
    for contexts in [&[][..], &["Plan", "Model"], &["Plan"]] {
        let expected = core.product_meshes_in(None, "Body", contexts).unwrap();
        assert_eq!(read(contexts).unwrap(), list(to_records(&expected)));
    }
    assert_eq!(read(&["/"]), Err(OpenbimIfcStatus::InvalidValue));
}

#[cfg(not(feature = "mesh"))]
#[test]
fn meshes_refuse_without_the_feature() {
    use crate::capability_tests::last_code;

    let model = parse(&fixture());
    let mut meshes = 0;
    // SAFETY: valid out-pointer.
    let status = unsafe { openbim_ifc_v0_1_model_product_meshes(model, null(), 0, &mut meshes) };
    assert_eq!(status, OpenbimIfcStatus::FeatureDisabled);
    assert_eq!(last_code(model), "feature-disabled");
    assert_eq!(meshes, 0, "no handle written");
    let mut curves = 0;
    // SAFETY: valid out-pointer and text.
    let status = unsafe {
        openbim_ifc_v0_1_model_product_curves(model, null(), 0, "Axis".as_ptr(), 4, &mut curves)
    };
    assert_eq!(status, OpenbimIfcStatus::FeatureDisabled);
    assert_eq!(curves, 0, "no handle written");
    assert_eq!(openbim_ifc_v0_1_model_destroy(model), OpenbimIfcStatus::Ok);
}
