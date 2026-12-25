//! What the reader reported, as unit resolution reads it (#615, #684).

use ifc_model::{EntityId, Model, RecordDamage};

use crate::UnitError;

/// The reader's diagnostics, sorted into what resolution must refuse.
#[derive(Debug, Clone)]
pub(crate) struct Damage(RecordDamage);

impl Damage {
    pub(crate) fn of(model: &Model) -> Result<Self, UnitError> {
        RecordDamage::of(model)
            .map(Self)
            .map_err(|_| UnitError::IncompleteModel {
                diagnostics: model.diagnostics().len(),
            })
    }

    /// Refuse a record the reader reported by id.
    pub(crate) fn check(&self, id: EntityId) -> Result<(), UnitError> {
        match self.0.reported(id) {
            Some(diagnostic) => Err(UnitError::DamagedRecord {
                entity: id,
                diagnostic,
            }),
            None => Ok(()),
        }
    }

    /// Pass a resolution through unless a skipped record names an id a kept
    /// record holds. One it reads is refused by [`Self::check`]; one it does
    /// not may still have swallowed records it would have read (#668).
    pub(crate) fn settle<T>(&self, resolved: T) -> Result<T, UnitError> {
        if self.0.held_id_skipped() {
            return Err(self.incomplete());
        }
        Ok(resolved)
    }

    /// `error`, that a unit is not declared, unless a skipped record may have
    /// declared it (#685).
    pub(crate) fn undeclared(&self, error: UnitError) -> UnitError {
        if self.0.held_id_skipped() {
            self.incomplete()
        } else {
            error
        }
    }

    /// The refusal for a model with no `IfcProject`: a skipped record may have
    /// been the project.
    pub(crate) fn no_project(&self) -> UnitError {
        if self.0.records_lost() {
            self.incomplete()
        } else {
            UnitError::NoProject
        }
    }

    fn incomplete(&self) -> UnitError {
        UnitError::IncompleteModel {
            diagnostics: self.0.diagnostics(),
        }
    }
}
