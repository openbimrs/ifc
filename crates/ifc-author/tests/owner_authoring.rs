//! Ownership authoring.
//!
//! `IfcOwnerHistory` is the provenance record every `IfcRoot` subtype carries.
//! Domain crates in this workspace write a null there; these tests cover the
//! shared write side that lets a caller supply a real one.

use ifc_author::{
    add_application, add_organization, add_owner_history, add_person, add_person_and_organization,
    ApplicationDraft, AuthorError, OrganizationDraft, OwnerHistoryDraft, PersonDraft,
};
use ifc_model::{Model, Transaction, Value};
use ifc_schema::{Schema, SchemaVersion};

fn schema(version: SchemaVersion) -> &'static Schema {
    ifc_schema::for_version(version).expect("bundled")
}

#[test]
fn a_full_ownership_chain_commits() {
    let mut model = Model::default();
    let mut tx = Transaction::new(&model);
    let person = add_person(&mut tx, PersonDraft::new().family_name("Schroedter"))
        .expect("a named person is valid");
    let org = add_organization(&mut tx, OrganizationDraft::new("OpenBIM.rs"))
        .expect("a named organization is valid");
    let user = add_person_and_organization(&mut tx, person, org);
    let app = add_application(
        &mut tx,
        ApplicationDraft::new(org, "0.1.0", "openbim-ifc", "openbim-ifc"),
    )
    .expect("a complete application is valid");
    let history = add_owner_history(
        &mut tx,
        schema(SchemaVersion::Ifc4),
        OwnerHistoryDraft::new(user, app, 1_700_000_000).change_action("ADDED"),
    )
    .expect("a well formed ownership record");
    tx.commit(&mut model).expect("ownership chain commits");
    assert!(model.get(history).is_some(), "history reached the model");
}

#[test]
fn a_person_identifying_nobody_is_refused() {
    let model = Model::default();
    let mut tx = Transaction::new(&model);
    assert!(
        add_person(&mut tx, PersonDraft::default()).is_err(),
        "a person with no identification, family or given name names nobody"
    );
}

#[test]
fn a_change_action_outside_the_enumeration_is_refused() {
    let model = Model::default();
    let mut tx = Transaction::new(&model);
    let person = add_person(&mut tx, PersonDraft::new().given_name("A")).expect("person");
    let org = add_organization(&mut tx, OrganizationDraft::new("Org")).expect("org");
    let user = add_person_and_organization(&mut tx, person, org);
    let app = add_application(&mut tx, ApplicationDraft::new(org, "1", "f", "i")).expect("app");
    let refused = add_owner_history(
        &mut tx,
        schema(SchemaVersion::Ifc4),
        OwnerHistoryDraft::new(user, app, 1).change_action("CREATED"),
    );
    assert!(
        refused.is_err(),
        "CREATED is not an IfcChangeActionEnum constant; it would serialize as \
         an unparseable enumeration token"
    );
}

#[test]
fn a_record_modified_before_it_existed_is_refused() {
    let model = Model::default();
    let mut tx = Transaction::new(&model);
    let person = add_person(&mut tx, PersonDraft::new().given_name("A")).expect("person");
    let org = add_organization(&mut tx, OrganizationDraft::new("Org")).expect("org");
    let user = add_person_and_organization(&mut tx, person, org);
    let app = add_application(&mut tx, ApplicationDraft::new(org, "1", "f", "i")).expect("app");
    let refused = add_owner_history(
        &mut tx,
        schema(SchemaVersion::Ifc4),
        OwnerHistoryDraft::new(user, app, 1_700_000_000).last_modified_date(1_600_000_000),
    );
    assert!(
        refused.is_err(),
        "a LastModifiedDate before CreationDate parses and validates while \
         silently corrupting any audit trail built on it"
    );
}

/// `IfcChangeActionEnum` is the release's own: IFC2X3 TC1 declares
/// `MODIFIEDADDED` and `MODIFIEDDELETED` and no `NOTDEFINED`, IFC4 the
/// reverse (#571).
#[test]
fn a_change_action_is_checked_against_the_release() {
    let model = Model::default();
    for (version, action, accepted) in [
        (SchemaVersion::Ifc2x3, "MODIFIEDADDED", true),
        (SchemaVersion::Ifc2x3, "NOTDEFINED", false),
        (SchemaVersion::Ifc4, "MODIFIEDADDED", false),
        (SchemaVersion::Ifc4, "NOTDEFINED", true),
        (SchemaVersion::Ifc4x3, "notdefined", true),
    ] {
        let mut tx = Transaction::new(&model);
        let person = add_person(&mut tx, PersonDraft::new().given_name("A")).expect("person");
        let org = add_organization(&mut tx, OrganizationDraft::new("Org")).expect("org");
        let user = add_person_and_organization(&mut tx, person, org);
        let app = add_application(&mut tx, ApplicationDraft::new(org, "1", "f", "i")).expect("app");
        let staged = add_owner_history(
            &mut tx,
            schema(version),
            OwnerHistoryDraft::new(user, app, 1).change_action(action),
        );
        match staged {
            Ok(id) => {
                assert!(accepted, "{version:?} {action}");
                let mut model = Model::default();
                tx.commit(&mut model).expect("commits");
                assert_eq!(
                    model.get(id).expect("present").attributes[3],
                    Value::Enum(action.to_ascii_uppercase().into())
                );
            }
            Err(AuthorError::NotEnumerationMember { constant, .. }) => {
                assert!(!accepted, "{version:?} {action}");
                assert_eq!(constant, action);
            }
            Err(other) => panic!("{version:?} {action}: {other:?}"),
        }
    }
}
