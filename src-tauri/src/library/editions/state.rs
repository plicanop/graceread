//! Track B. Fail closed until the optimistic store is implemented.
use super::{Edition, EditionState, SqliteJobStore, StateError};

pub(super) fn load(
    _store: &SqliteJobStore,
    _edition: &Edition,
) -> Result<EditionState, StateError> {
    Err(StateError::Storage)
}

pub(super) fn save(
    _store: &SqliteJobStore,
    _edition: &Edition,
    _state: EditionState,
) -> Result<EditionState, StateError> {
    Err(StateError::Storage)
}
